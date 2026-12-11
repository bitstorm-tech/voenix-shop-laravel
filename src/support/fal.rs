//! fal.ai, the paid image provider: the storefront's generation and the admin's background removal.
//! Every way a call can fail ends in `None` with the reason in the log; nothing the provider wrote
//! is ever logged, and the paid call is never retried.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;

use laravel::http::client::{Client, StreamedResponse, reqwest};
use laravel::prelude::*;
use laravel::stream::TryStreamExt;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::config::services::Generator;
use crate::models::{ImageModel, PrintAspectRatio};
use crate::support::images;

/// Bria RMBG 2.0, $0.018 per image.
const BACKGROUND_REMOVAL_URL: &str = "https://fal.run/fal-ai/bria/background/remove";
/// How large one picture may be: the upload, the provider's answer and the generated image.
pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const TIMEOUT_SECONDS: i64 = 120;
const MAX_REDIRECTS: usize = 5;

/// No redirect is followed automatically: the paid call never, the download only hop by hop
/// after checking where it leads.
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new().configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
});

/// Image bytes with their real type, one of `image/jpeg`, `image/png` or `image/webp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
}

#[derive(Deserialize)]
struct FalImage {
    #[serde(default)]
    url: String,
}

/// Generates the design from the customer's photo and the composed prompt with the prompt's model,
/// in the article's print shape. In dummy mode the photo comes back unchanged.
pub async fn generate(image: &Image, prompt: &str, aspect_ratio: PrintAspectRatio, model: ImageModel) -> Option<Image> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        images: Vec<FalImage>,
    }

    if is_dummy_mode() {
        return Some(image.clone());
    }
    let answer: Answer = call(
        "generation",
        edit_url(model),
        generation_body(image, prompt, aspect_ratio, model),
    )
    .await?;
    let Some(result) = answer.images.into_iter().next() else {
        tracing::error!("fal.ai answered a generation without an image");
        return None;
    };

    download(&result.url).await
}

/// Cuts the subject out of an admin's image. In dummy mode the image comes back unchanged.
pub async fn remove_background(image: &Image) -> Option<Image> {
    #[derive(Deserialize)]
    struct Answer {
        image: Option<FalImage>,
    }

    if is_dummy_mode() {
        return Some(image.clone());
    }
    let answer: Answer = call(
        "background removal",
        BACKGROUND_REMOVAL_URL,
        json!({ "image_url": data_uri(image) }),
    )
    .await?;
    let Some(result) = answer.image else {
        tracing::error!("fal.ai answered a background removal without an image");
        return None;
    };

    download(&result.url).await
}

/// The type the bytes really are, judged by their signature.
pub fn image_content_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("image/png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

/// One fixed URL per model, so no setting can point the paid call anywhere else.
fn edit_url(model: ImageModel) -> &'static str {
    match model {
        ImageModel::NanoBanana => "https://fal.run/fal-ai/nano-banana-2/edit",
        ImageModel::GptImage => "https://fal.run/openai/gpt-image-2.6/sunburst/edit",
    }
}

/// The models share `image_urls`, `prompt` and `num_images`, not the size. GPT Image has no ratio
/// field; its explicit pixel sizes match Nano Banana 2's 1K outputs.
fn generation_body(
    image: &Image,
    prompt: &str,
    aspect_ratio: PrintAspectRatio,
    model: ImageModel,
) -> serde_json::Value {
    let image_urls = [data_uri(image)];
    match model {
        ImageModel::NanoBanana => {
            json!({ "image_urls": image_urls, "prompt": prompt, "num_images": 1, "aspect_ratio": aspect_ratio })
        }
        ImageModel::GptImage => {
            let (width, height) = match aspect_ratio {
                PrintAspectRatio::Wide => (1376, 768),
                PrintAspectRatio::Square => (1024, 1024),
            };
            json!({
                "image_urls": image_urls,
                "prompt": prompt,
                "num_images": 1,
                "image_size": { "width": width, "height": height },
                "quality": "high",
            })
        }
    }
}

fn is_dummy_mode() -> bool {
    laravel::config().section::<Generator>().dummy_mode
}

/// fal.ai wants the input image inline, not as a URL.
fn data_uri(image: &Image) -> String {
    use base64::Engine;

    format!(
        "data:{};base64,{}",
        image.content_type,
        base64::engine::general_purpose::STANDARD.encode(&image.bytes)
    )
}

async fn call<T: DeserializeOwned>(what: &str, endpoint: &str, body: serde_json::Value) -> Option<T> {
    let api_key = laravel::config()
        .section::<Generator>()
        .api_key
        .clone()
        .unwrap_or_default();
    let response = CLIENT
        .post(endpoint)
        .header("authorization", format!("Key {api_key}"))
        .json(body)
        .timeout(TIMEOUT_SECONDS.seconds())
        .stream()
        .await;
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            tracing::error!(
                timeout = error.is_timeout(),
                "The fal.ai {what} call could not reach the provider"
            );
            return None;
        }
    };
    if !response.successful() {
        tracing::error!(status = response.status().as_u16(), "fal.ai refused a {what}");
        return None;
    }
    let Some(payload) = read_capped(response).await else {
        tracing::error!("The fal.ai {what} answer was unreadable or larger than {MAX_IMAGE_BYTES} bytes");
        return None;
    };

    serde_json::from_slice(&payload)
        .inspect_err(|_| tracing::error!("The fal.ai {what} answer could not be read"))
        .ok()
}

/// Fetches the result the answer names, following at most five redirects, each checked anew.
async fn download(url: &str) -> Option<Image> {
    let Some(mut current) = allowed_download_url(url, None) else {
        tracing::error!("fal.ai named a result URL that is not an allowed https URL");
        return None;
    };
    let mut hops = 0;
    let response = loop {
        let response = match CLIENT
            .get(current.as_str())
            .timeout(TIMEOUT_SECONDS.seconds())
            .stream()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                tracing::error!(
                    timeout = error.is_timeout(),
                    "The fal.ai result could not be downloaded"
                );
                return None;
            }
        };
        if !response.redirect() {
            break response;
        }
        hops += 1;
        if hops > MAX_REDIRECTS {
            tracing::error!("Downloading a fal.ai result exceeded {MAX_REDIRECTS} redirects");
            return None;
        }
        let Some(next) = response
            .header("location")
            .and_then(|location| allowed_download_url(location, Some(&current)))
        else {
            tracing::error!("Downloading a fal.ai result redirected to a missing or disallowed URL");
            return None;
        };
        current = next;
    };
    if !response.successful() {
        tracing::error!(
            status = response.status().as_u16(),
            "Downloading a fal.ai result was refused"
        );
        return None;
    }
    let Some(bytes) = read_capped(response).await else {
        tracing::error!("The fal.ai result was unreadable or larger than {MAX_IMAGE_BYTES} bytes");
        return None;
    };
    let (bytes, inspected) = laravel::task::spawn_blocking(move || {
        let inspected = images::codec::inspect(&bytes, None);
        (bytes, inspected)
    })
    .await
    .ok()?;
    let format = match inspected {
        Ok(format) => format,
        Err(rejection) => {
            tracing::error!(%rejection, "The fal.ai result is not a valid JPEG, PNG or WebP image");
            return None;
        }
    };

    Some(Image {
        bytes,
        content_type: format.content_type(),
    })
}

/// The body, or `None` as soon as it exceeds the cap, whatever `Content-Length` announced.
async fn read_capped(response: StreamedResponse) -> Option<Vec<u8>> {
    let mut chunks = response.chunks();
    let mut bytes = Vec::new();
    while let Some(chunk) = chunks.try_next().await.ok()? {
        if bytes.len() + chunk.len() > MAX_IMAGE_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }

    Some(bytes)
}

/// Only an external `https` URL without credentials, never one pointing into a private network,
/// so a provider answer cannot make this server fetch from its own surroundings.
fn allowed_download_url(raw: &str, base: Option<&reqwest::Url>) -> Option<reqwest::Url> {
    let url = match base {
        Some(base) => base.join(raw).ok()?,
        None => reqwest::Url::parse(raw).ok()?,
    };
    let host = url.host_str()?;
    let is_external = match host.trim_start_matches('[').trim_end_matches(']').parse() {
        Ok(IpAddr::V4(address)) => !is_internal_ipv4(address),
        Ok(IpAddr::V6(address)) => !is_internal_ipv6(address),
        Err(_) => !is_internal_domain(host),
    };

    (url.scheme() == "https" && url.username().is_empty() && url.password().is_none() && is_external).then_some(url)
}

fn is_internal_domain(domain: &str) -> bool {
    let domain = domain.trim_end_matches('.').to_ascii_lowercase();

    domain.is_empty()
        || domain == "localhost"
        || [".localhost", ".local", ".internal"]
            .iter()
            .any(|suffix| domain.ends_with(suffix))
}

fn is_internal_ipv4(address: Ipv4Addr) -> bool {
    let [a, b, ..] = address.octets();

    matches!(
        (a, b),
        (0 | 10 | 127, _) | (169, 254) | (172, 16..=31) | (192, 168) | (100, 64..=127) | (224.., _)
    )
}

fn is_internal_ipv6(address: Ipv6Addr) -> bool {
    if let Some(mapped) = address.to_ipv4_mapped() {
        return is_internal_ipv4(mapped);
    }
    let segments = address.segments();

    address.is_unspecified()
        || address.is_loopback()
        || segments[0] & 0xfe00 == 0xfc00
        || segments[0] & 0xffc0 == 0xfe80
        || segments[0] & 0xff00 == 0xff00
        || segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_external_https_urls_may_be_downloaded() {
        for allowed in [
            "https://v3.fal.media/files/a.png",
            "https://1.1.1.1/a.png",
            "https://[2606:4700::1]/a",
        ] {
            assert!(allowed_download_url(allowed, None).is_some(), "{allowed}");
        }
        for refused in [
            "http://v3.fal.media/a.png",
            "https://user:secret@fal.media/a.png",
            "https://localhost/a.png",
            "https://cache.internal./a.png",
            "https://127.0.0.1/a.png",
            "https://10.0.0.8/a.png",
            "https://169.254.169.254/latest",
            "https://172.20.0.1/a.png",
            "https://100.100.0.1/a.png",
            "https://[::1]/a.png",
            "https://[::ffff:192.168.0.1]/a.png",
            "https://[fd00::1]/a.png",
            "https://[fe80::1]/a.png",
            "https://[64:ff9b::a00:1]/a.png",
            "not a url",
        ] {
            assert!(allowed_download_url(refused, None).is_none(), "{refused}");
        }
    }

    #[test]
    fn a_redirect_is_resolved_against_the_current_url() {
        let base = reqwest::Url::parse("https://v3.fal.media/files/a.png").unwrap();

        assert_eq!(
            allowed_download_url("/files/b.png", Some(&base)).map(String::from),
            Some("https://v3.fal.media/files/b.png".to_owned())
        );
        assert!(allowed_download_url("http://v3.fal.media/b.png", Some(&base)).is_none());
    }

    #[test]
    fn the_image_type_is_read_from_the_signature() {
        assert_eq!(image_content_type(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(image_content_type(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(image_content_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_content_type(b"GIF89a"), None);
    }
}
