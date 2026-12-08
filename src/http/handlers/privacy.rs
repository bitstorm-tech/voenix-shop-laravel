use laravel::inertia::{self, Page, props};

use crate::support::iubenda;

pub async fn show() -> Page {
    let documents = iubenda::privacy_documents()
        .await
        .inspect_err(|error| tracing::warn!("The privacy policy could not be read from iubenda: {error}"))
        .ok();

    inertia::render("Shop/Privacy", props! { documents })
}
