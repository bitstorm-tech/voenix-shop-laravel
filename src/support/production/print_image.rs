use std::io::Cursor;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use laravel::storage;

/// The partner scales a design onto the garment; beyond this many pixels nothing improves.
pub const MAX_EDGE_PIXELS: u32 = 4096;
/// The cap when a large-format or high-DPI product needs more than `MAX_EDGE_PIXELS`.
const MAX_LARGE_EDGE_PIXELS: u32 = 8000;
/// 9.5 MiB: below the partner's 10 MB limit, with room for the multipart envelope.
const MAX_PNG_BYTES: usize = 9_961_472;
/// Three halvings take a 4096 px edge to 512 px; anything beyond that is not a print image.
const MAX_SHRINK_ATTEMPTS: u32 = 3;
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;

/// The pixels a product type needs on its print area at its print DPI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MinimumPixels {
    pub width: u32,
    pub height: u32,
}

/// The PNG the partner's design upload takes, from a stored print image, or the bounded code why
/// not. The longest edge is capped at `MAX_EDGE_PIXELS`, or the image is stretched up to
/// `minimum` (at most `MAX_LARGE_EDGE_PIXELS`) for a large-format product. While the PNG is over
/// the byte budget it is halved, at most three times. Transparency is kept.
pub async fn png(path: &str, minimum: Option<MinimumPixels>) -> laravel::Result<Result<Vec<u8>, &'static str>> {
    if storage::missing(path).await? {
        return Ok(Err("PRINT_IMAGE_MISSING"));
    }
    let bytes = storage::get_with_limit(path, MAX_SOURCE_BYTES).await?;

    Ok(laravel::task::spawn_blocking(move || encode(&bytes, minimum, MAX_PNG_BYTES)).await?)
}

fn encode(bytes: &[u8], minimum: Option<MinimumPixels>, max_bytes: usize) -> Result<Vec<u8>, &'static str> {
    let Ok(source) = image::load_from_memory(bytes) else {
        tracing::warn!("A SPOD print image could not be decoded");
        return Err("PRINT_IMAGE_UNREADABLE");
    };
    let minimum = minimum.unwrap_or_default();
    let (min_width, min_height) = (
        minimum.width.min(MAX_LARGE_EDGE_PIXELS),
        minimum.height.min(MAX_LARGE_EDGE_PIXELS),
    );
    let (width, height) = (source.width(), source.height());
    let mut image = if width < min_width || height < min_height {
        let scale = (f64::from(min_width) / f64::from(width)).max(f64::from(min_height) / f64::from(height));
        source.resize_exact(
            ((f64::from(width) * scale).ceil() as u32).min(MAX_LARGE_EDGE_PIXELS),
            ((f64::from(height) * scale).ceil() as u32).min(MAX_LARGE_EDGE_PIXELS),
            FilterType::Lanczos3,
        )
    } else {
        let ceiling = MAX_EDGE_PIXELS.max(min_width).max(min_height);
        if width > ceiling || height > ceiling {
            source.resize(ceiling, ceiling, FilterType::Lanczos3)
        } else {
            source
        }
    };

    let mut png = png_bytes(&image)?;
    for shrinks in 0.. {
        if png.len() <= max_bytes {
            break;
        }
        if shrinks == MAX_SHRINK_ATTEMPTS {
            return Err("PRINT_IMAGE_TOO_LARGE");
        }
        image = image.resize_exact(
            (image.width() / 2).max(1),
            (image.height() / 2).max(1),
            FilterType::Triangle,
        );
        png = png_bytes(&image)?;
    }

    Ok(png)
}

fn png_bytes(image: &DynamicImage) -> Result<Vec<u8>, &'static str> {
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| "PRINT_IMAGE_UNREADABLE")?;

    Ok(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(width: u32, height: u32) -> Vec<u8> {
        let mut seed = 7u32;
        let image = image::RgbaImage::from_fn(width, height, |_, _| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            image::Rgba(seed.to_le_bytes())
        });
        png_bytes(&DynamicImage::ImageRgba8(image)).unwrap()
    }

    #[test]
    fn oversized_pngs_are_halved_until_they_fit() {
        let source = noise(64, 64);
        let fitted = encode(&source, None, source.len() / 2).unwrap();
        let decoded = image::load_from_memory(&fitted).unwrap();
        assert!(decoded.width() < 64);
        assert_eq!(encode(&source, None, 10), Err("PRINT_IMAGE_TOO_LARGE"));
    }

    #[test]
    fn large_format_products_stretch_the_image_up() {
        let stretched = encode(
            &noise(10, 20),
            Some(MinimumPixels {
                width: 100,
                height: 100,
            }),
            usize::MAX,
        )
        .unwrap();
        let decoded = image::load_from_memory(&stretched).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (100, 200));
        assert_eq!(encode(b"not an image", None, usize::MAX), Err("PRINT_IMAGE_UNREADABLE"));
    }
}
