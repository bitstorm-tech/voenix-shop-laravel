use laravel::inertia::{self, Page, props};

use crate::support::storefront;

/// The draft lives in the browser, so the page finds it by the id in its own URL.
pub async fn show() -> laravel::Result<Page> {
    let articles = storefront::articles().await?;

    Ok(inertia::render("Shop/Editor", props! { articles }))
}
