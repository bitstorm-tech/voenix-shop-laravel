use laravel::http::UploadedFile;
use laravel::storage;
use laravel::validation::invalid;

/// Stores an upload on the public disk before the row that names it exists and answers that name.
pub async fn store(folder: &str, file: UploadedFile) -> laravel::Result<String> {
    let path = file.store(folder).disk("public").await?;

    Ok(path.rsplit('/').next().unwrap_or(&path).to_owned())
}

/// The name must be one the upload answered; no row may point outside its folder.
pub async fn ensure_stored(folder: &str, filename: Option<&str>) -> laravel::Result<()> {
    let Some(filename) = filename else {
        return Ok(());
    };
    if !is_stored(folder, filename).await? {
        invalid!(example_image_filename => "The example image does not exist.");
    }

    Ok(())
}

pub async fn is_stored(folder: &str, filename: &str) -> laravel::Result<bool> {
    Ok(!filename.contains('/')
        && !filename.starts_with('.')
        && storage::disk("public")?.exists(&format!("{folder}/{filename}")).await?)
}

/// Deletes a file no row names any more. An orphan harms nobody, so a failed delete is only logged.
pub async fn delete_unused(
    folder: &str,
    filename: Option<String>,
    is_used: impl AsyncFnOnce(&str) -> laravel::Result<bool>,
) {
    let Some(filename) = filename else {
        return;
    };
    let result: laravel::Result<()> = async {
        if !is_used(&filename).await? {
            storage::disk("public")?.delete(&format!("{folder}/{filename}")).await?;
        }
        Ok(())
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, folder, filename, "could not delete an unused example image");
    }
}
