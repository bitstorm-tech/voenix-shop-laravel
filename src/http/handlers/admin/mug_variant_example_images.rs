use laravel::http::UploadedFile;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{MugPolicy, MugVariant};
use crate::support::example_images;

/// Stored before the mug is saved, so the editor can show it; a variant then names it.
#[laravel::input]
#[validate(authorize(MugPolicy::manage))]
pub struct ExampleImageInput {
    #[validate(
        required,
        mimes("image/png", "image/jpeg", "image/webp"),
        max_kilobytes(10240),
        label = "example image"
    )]
    pub file: UploadedFile,
}

#[derive(Serialize)]
pub struct StoredExampleImage {
    filename: String,
}

pub async fn store(Valid(input): Valid<ExampleImageInput>) -> laravel::Result<Json<StoredExampleImage>> {
    let filename = example_images::store(MugVariant::EXAMPLE_IMAGE_FOLDER, input.file).await?;

    Ok(Json(StoredExampleImage { filename }))
}
