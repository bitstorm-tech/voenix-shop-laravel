use laravel::inertia::{self, Page, props};

use crate::support::storefront;

pub async fn show() -> laravel::Result<Page> {
    let articles = storefront::articles().await?;
    let prompts = storefront::prompts().await?;

    Ok(inertia::render("Shop/Wizard", props! { articles, prompts }))
}
