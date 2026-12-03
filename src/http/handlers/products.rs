use laravel::inertia::{self, Page, props};

use crate::support::storefront;

/// The one product listing; the page narrows it by category, subcategory and article type.
pub async fn index() -> laravel::Result<Page> {
    let articles = storefront::articles().await?;

    Ok(inertia::render("Shop/Products", props! { articles }))
}
