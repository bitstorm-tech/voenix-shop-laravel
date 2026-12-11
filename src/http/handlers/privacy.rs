use laravel::inertia::{self, Page, props};

use crate::support::iubenda;
use crate::support::logging::error_details;

pub async fn show() -> Page {
    let documents = iubenda::privacy_documents()
        .await
        .inspect_err(|error| {
            tracing::warn!(
                error = error_details(error),
                "The privacy policy could not be read from iubenda"
            )
        })
        .ok();

    inertia::render("Shop/Privacy", props! { documents })
}
