use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::storage::{self, Disk, Metadata, NotFound};
use laravel::task;
use laravel::time::Timestamp;
use laravel::time::fmt::rfc2822;
use serde::{Deserialize, Serialize};

pub mod codec;
pub mod orphans;

pub use codec::{Format, MAX_BYTES, Rejection};

/// Where an original lives: the public disk, served to everyone, or the private default disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Public,
    Private,
}

impl Visibility {
    pub fn disk(self) -> laravel::Result<Disk> {
        match self {
            Self::Public => storage::disk("public"),
            Self::Private => storage::default_disk(),
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
        }
    }

    const fn cache_control(self) -> &'static str {
        match self {
            Self::Public => "public, max-age=86400",
            Self::Private => "private, max-age=3600",
        }
    }
}

/// Holds the resized copies; deleting it costs only their recomputation.
pub const CACHE_DISK: &str = "image-cache";
/// Every width is a cache directory and the public route is anonymous, so a free width would let
/// anyone fill the disk...
pub const WIDTHS: [u32; 5] = [80, 200, 400, 1000, 1600];
/// Stored originals passed the upload's 10 MiB, but their WebP may be larger; the pixel cap bounds the decode.
const MAX_ORIGINAL_BYTES: u64 = 64 * 1024 * 1024;

/// Stores an image upright as `<uuid>.webp` in `folder` and answers the new name.
pub async fn store(
    visibility: Visibility,
    folder: &str,
    bytes: Vec<u8>,
    declared: Option<String>,
) -> laravel::Result<String> {
    let webp = task::spawn_blocking(move || codec::normalize(&bytes, declared.as_deref())).await??;
    let filename = format!("{}.webp", laravel::str::uuid());
    visibility.disk()?.put(&format!("{folder}/{filename}"), webp).await?;

    Ok(filename)
}

pub async fn store_upload(visibility: Visibility, folder: &str, file: &UploadedFile) -> laravel::Result<String> {
    let declared = file.client_content_type().map(str::to_owned);

    store(visibility, folder, file.bytes().await?, declared).await
}

/// Deletes an original and every resized copy of it; a missing file is no error.
pub async fn delete(visibility: Visibility, path: &str) -> laravel::Result<()> {
    visibility.disk()?.delete(path).await?;
    let cache = storage::disk(CACHE_DISK)?;
    for width in WIDTHS {
        cache.delete(&cache_path(visibility, width, path)).await?;
    }

    Ok(())
}

/// The width a request names; any other is a `400`.
pub fn width(requested: &str) -> laravel::Result<u32> {
    requested
        .parse()
        .ok()
        .filter(|width| WIDTHS.contains(width))
        .ok_or_else(|| laravel::abort(400))
}

/// The original at `path` scaled to `width`, with validators and conditional answers. The copy in
/// the cache serves while it is not older than the original; without the original it is a `404`.
pub async fn response(visibility: Visibility, width: u32, path: &str, request: &Request) -> laravel::Result<Response> {
    let format = Format::of_path(path)
        .filter(|_| is_safe_path(path))
        .ok_or_else(|| laravel::abort(404))?;
    let original = match visibility.disk()?.metadata(path).await {
        Err(error) if error.is::<NotFound>() => return Err(laravel::abort(404)),
        metadata => metadata?,
    };
    let cache = storage::disk(CACHE_DISK)?;
    let cached_path = cache_path(visibility, width, path);
    let cached = match fresh(&cache, &cached_path, &original).await? {
        Some(cached) => cached,
        None => derive(visibility, path, width, format, &cache, &cached_path, &original).await?,
    };

    let modified = cached.last_modified.unwrap_or(UNIX_EPOCH);
    let etag = format!("\"{:x}-{:x}\"", cached.size, millis(modified));
    let last_modified = rfc2822::DateTimePrinter::new().timestamp_to_rfc9110_string(&Timestamp::try_from(modified)?)?;
    let headers = [
        ("cache-control", visibility.cache_control().to_owned()),
        ("etag", etag.clone()),
        ("last-modified", last_modified),
    ];
    if is_not_modified(request, &etag, modified) {
        return Ok(StatusCode::NOT_MODIFIED.with_headers(headers));
    }

    Ok(cache
        .response(&cached_path)?
        .content_type(format.content_type())
        .with_headers(headers))
}

/// A relative path that stays below its root and names no temporary (dot) file.
pub fn is_safe_path(path: &str) -> bool {
    !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !segment.trim().is_empty() && !segment.starts_with('.'))
}

fn cache_path(visibility: Visibility, width: u32, path: &str) -> String {
    format!("{}/{width}/{path}", visibility.name())
}

async fn fresh(cache: &Disk, cached_path: &str, original: &Metadata) -> laravel::Result<Option<Metadata>> {
    let cached = match cache.metadata(cached_path).await {
        Err(error) if error.is::<NotFound>() => return Ok(None),
        metadata => metadata?,
    };

    Ok((cached.last_modified >= original.last_modified).then_some(cached))
}

/// Concurrent misses for one copy wait for the first, then find it fresh...
static DERIVING: LazyLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Mutex::default);

async fn derive(
    visibility: Visibility,
    path: &str,
    width: u32,
    format: Format,
    cache: &Disk,
    cached_path: &str,
    original: &Metadata,
) -> laravel::Result<Metadata> {
    let running = DERIVING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(cached_path.to_owned())
        .or_default()
        .clone();
    let _turn = running.lock().await;
    let derived = async {
        if let Some(cached) = fresh(cache, cached_path, original).await? {
            return Ok(cached);
        }
        let bytes = visibility.disk()?.get_with_limit(path, MAX_ORIGINAL_BYTES).await?;
        let resized = task::spawn_blocking(move || codec::resize(&bytes, width, format)).await??;
        cache.put(cached_path, resized).await?;
        cache.metadata(cached_path).await
    }
    .await;
    DERIVING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(cached_path);

    derived
}

fn is_not_modified(request: &Request, etag: &str, modified: SystemTime) -> bool {
    if let Some(if_none_match) = request.header("if-none-match") {
        return if_none_match
            .split(',')
            .map(|tag| tag.trim().trim_start_matches("W/"))
            .any(|tag| tag == "*" || tag == etag);
    }
    let since = request
        .header("if-modified-since")
        .and_then(|value| rfc2822::parse(value).ok())
        .map(|since| since.timestamp());

    since.is_some_and(|since| {
        Timestamp::try_from(modified).is_ok_and(|modified| modified.as_second() <= since.as_second())
    })
}

fn millis(time: SystemTime) -> u128 {
    time.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()
}
