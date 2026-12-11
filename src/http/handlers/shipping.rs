use laravel::inertia::{self, Page, props};

use crate::http::handlers::countries;

pub async fn show() -> laravel::Result<Page> {
    let countries = countries::destinations().await?;

    Ok(inertia::render("Shop/Shipping", props! { countries }))
}
