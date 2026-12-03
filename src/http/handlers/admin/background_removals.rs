use laravel::http::UploadedFile;
use laravel::prelude::*;

use crate::models::PromptPolicy;
use crate::support::fal::{self, Image};

/// An image from the admin's image editor; nothing is stored.
// Whoever manages prompts manages the catalog's example images, which the editor serves...
#[laravel::input]
#[validate(authorize(PromptPolicy::manage))]
pub struct BackgroundRemoval {
    #[validate(
        required,
        mimes("image/png", "image/jpeg", "image/webp"),
        max_kilobytes(10240),
        label = "image"
    )]
    pub file: UploadedFile,
}

/// Answers the cut-out. Admin-only and not rate limited, but every call costs fal.ai money.
pub async fn store(Valid(input): Valid<BackgroundRemoval>) -> laravel::Result<Response> {
    let bytes = input.file.bytes().await?.to_vec();
    let image = Image {
        content_type: fal::image_content_type(&bytes).unwrap_or("image/jpeg"),
        bytes,
    };
    let Some(cut_out) = fal::remove_background(&image).await else {
        return Err(laravel::abort_with(502, "The background could not be removed."));
    };

    Ok(Response::new(cut_out.bytes)
        .with_headers([("content-type", cut_out.content_type), ("cache-control", "no-store")]))
}
