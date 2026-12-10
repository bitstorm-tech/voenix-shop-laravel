use laravel::task;
use laravel::validation::{Field, RuleError, ValidationRule};

use crate::support::images::{MAX_BYTES, Rejection, codec};

/// A JPEG, PNG or WebP upload of its declared type, at most 10 MiB and 40 megapixels, whose
/// every pixel decodes.
pub struct Image;

impl ValidationRule for Image {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(file) = field.value.and_then(|value| value.as_file()) else {
            return Err(field.reject(Rejection::Unsupported.to_string()));
        };
        if file.size() > MAX_BYTES as u64 {
            return Err(field.reject(Rejection::TooLarge.to_string()));
        }
        let bytes = file.bytes().await.map_err(|error| RuleError::Failed(error.into()))?;
        let declared = file.client_content_type().map(str::to_owned);
        let inspected = task::spawn_blocking(move || codec::inspect(&bytes, declared.as_deref()))
            .await
            .map_err(|error| RuleError::Failed(error.into()))?;

        inspected
            .map(|_| ())
            .map_err(|rejection| field.reject(rejection.to_string()))
    }
}
