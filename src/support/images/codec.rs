use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};
use laravel::errors::Status;
use webp::{Encoder, WebPConfig};

/// The most bytes an image may have.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// A 40-megapixel image alone decodes to about 160 MB.
const MAX_PIXELS: u64 = 40_000_000;
/// WebP holds no longer edge, and every stored image is a WebP.
const MAX_EDGE: u32 = 16_383;
const QUALITY: u8 = 85;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
}

impl Format {
    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    /// The format a stored name asks for, by its extension.
    pub fn of_path(path: &str) -> Option<Self> {
        let (_, extension) = path.rsplit_once('.')?;
        match extension.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "png" => Some(Self::Png),
            "webp" => Some(Self::Webp),
            _ => None,
        }
    }

    fn of_content_type(value: &str) -> Option<Self> {
        let essence = value.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
        match essence.as_str() {
            "image/jpeg" | "image/jpg" => Some(Self::Jpeg),
            "image/png" => Some(Self::Png),
            "image/webp" => Some(Self::Webp),
            _ => None,
        }
    }

    const fn of_image_format(format: ImageFormat) -> Option<Self> {
        match format {
            ImageFormat::Jpeg => Some(Self::Jpeg),
            ImageFormat::Png => Some(Self::Png),
            ImageFormat::WebP => Some(Self::Webp),
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error, Status)]
#[status(422)]
pub enum Rejection {
    #[error("Only JPEG, PNG and WebP images are supported.")]
    Unsupported,
    #[error("The image must not be empty.")]
    Empty,
    #[error("The image must not exceed 10 MiB.")]
    TooLarge,
    #[error("The image must not exceed 40 megapixels.")]
    TooManyPixels,
    #[error("The image must not be wider or taller than 16383 pixels.")]
    TooLong,
    #[error("The declared and the actual image format differ.")]
    Mismatch,
    #[error("The image data is invalid.")]
    Invalid,
}

/// The format of untrusted bytes after decoding every pixel. `declared` is the content type the
/// sender named, if any; it must name the format the bytes really are.
pub fn inspect(bytes: &[u8], declared: Option<&str>) -> Result<Format, Rejection> {
    decode(bytes, declared, MAX_BYTES).map(|(format, _)| format)
}

/// The image as an upright lossy WebP: the encoders drop the EXIF orientation, so a photo would
/// otherwise stay sideways.
pub fn normalize(bytes: &[u8], declared: Option<&str>) -> Result<Vec<u8>, Rejection> {
    let (_, image) = decode(bytes, declared, MAX_BYTES)?;

    webp(&image)
}

/// The stored original scaled to `width`, keeping its aspect ratio, in `format`. A smaller original
/// is scaled up. Its size is the caller's to limit.
pub fn resize(bytes: &[u8], width: u32, format: Format) -> Result<Vec<u8>, Rejection> {
    let (_, image) = decode(bytes, None, usize::MAX)?;
    let height = (u64::from(image.height()) * u64::from(width)).div_ceil(u64::from(image.width()).max(1));
    let resized = image.resize_exact(
        width,
        u32::try_from(height.max(1)).unwrap_or(u32::MAX),
        FilterType::Lanczos3,
    );

    let mut encoded = Vec::new();
    match format {
        Format::Jpeg => on_white(&resized)
            .write_with_encoder(JpegEncoder::new_with_quality(&mut encoded, QUALITY))
            .map_err(|_| Rejection::Invalid)?,
        Format::Png => resized
            .write_with_encoder(PngEncoder::new(&mut encoded))
            .map_err(|_| Rejection::Invalid)?,
        Format::Webp => encoded = webp(&resized)?,
    }

    Ok(encoded)
}

fn decode(bytes: &[u8], declared: Option<&str>, max_bytes: usize) -> Result<(Format, DynamicImage), Rejection> {
    let declared = declared
        .map(|value| Format::of_content_type(value).ok_or(Rejection::Unsupported))
        .transpose()?;
    if bytes.is_empty() {
        return Err(Rejection::Empty);
    }
    if bytes.len() > max_bytes {
        return Err(Rejection::TooLarge);
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| Rejection::Invalid)?;
    let format = reader
        .format()
        .and_then(Format::of_image_format)
        .ok_or(Rejection::Unsupported)?;
    if declared.is_some_and(|declared| declared != format) {
        return Err(Rejection::Mismatch);
    }
    let mut decoder = reader.into_decoder().map_err(|_| Rejection::Invalid)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(Rejection::TooManyPixels);
    }
    if width.max(height) > MAX_EDGE {
        return Err(Rejection::TooLong);
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| Rejection::Invalid)?;
    image.apply_orientation(orientation);

    Ok((format, image))
}

/// Lossy, with the alpha channel kept at full quality: SPOD motifs need their transparency.
fn webp(image: &DynamicImage) -> Result<Vec<u8>, Rejection> {
    let (width, height) = (image.width(), image.height());
    let pixels;
    let encoder = if image.color().has_alpha() {
        pixels = image.to_rgba8().into_raw();
        Encoder::from_rgba(&pixels, width, height)
    } else {
        pixels = image.to_rgb8().into_raw();
        Encoder::from_rgb(&pixels, width, height)
    };
    let mut config = WebPConfig::new().map_err(|()| Rejection::Invalid)?;
    config.quality = f32::from(QUALITY);
    config.alpha_quality = 100;
    config.method = 4;
    config.use_sharp_yuv = 1;

    encoder
        .encode_advanced(&config)
        .map(|encoded| encoded.to_vec())
        .map_err(|_| Rejection::Invalid)
}

fn on_white(image: &DynamicImage) -> DynamicImage {
    let rgba = image.to_rgba8();
    let flattened = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [red, green, blue, alpha] = rgba.get_pixel(x, y).0;
        let blend = |channel: u8| {
            let value = u16::from(channel) * u16::from(alpha) + 255 * (255 - u16::from(alpha));
            u8::try_from(value / 255).unwrap_or(u8::MAX)
        };
        image::Rgb([blend(red), blend(green), blend(blue)])
    });

    DynamicImage::ImageRgb8(flattened)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            width,
            height,
            image::Rgba([10, 20, 30, 128]),
        ));
        let mut bytes = Vec::new();
        image.write_with_encoder(PngEncoder::new(&mut bytes)).unwrap();
        bytes
    }

    #[test]
    fn normalizing_keeps_transparency() {
        let webp = normalize(&png(4, 3), Some("image/png")).unwrap();
        let decoded = image::load_from_memory(&webp).unwrap();

        assert_eq!((decoded.width(), decoded.height()), (4, 3));
        assert!(decoded.color().has_alpha());
    }

    #[test]
    fn a_truncated_file_is_refused() {
        let bytes = png(64, 64);

        assert!(matches!(
            inspect(&bytes[..bytes.len() / 2], None),
            Err(Rejection::Invalid)
        ));
    }

    #[test]
    fn a_wrongly_declared_format_is_refused() {
        assert!(matches!(
            inspect(&png(2, 2), Some("image/jpeg")),
            Err(Rejection::Mismatch)
        ));
        assert!(matches!(
            inspect(&png(2, 2), Some("image/gif")),
            Err(Rejection::Unsupported)
        ));
    }

    #[test]
    fn resizing_keeps_the_aspect_ratio() {
        let resized = resize(&png(40, 20), 80, Format::Jpeg).unwrap();
        let decoded = image::load_from_memory(&resized).unwrap();

        assert_eq!((decoded.width(), decoded.height()), (80, 40));
    }
}
