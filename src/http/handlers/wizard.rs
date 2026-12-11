use laravel::inertia::{self, Page, props};

use crate::support::storefront;

pub async fn show() -> Page {
    inertia::render(
        "Shop/Wizard",
        props! {
            articles => inertia::lazy(storefront::articles),
            prompts => inertia::lazy(storefront::prompts),
        },
    )
}
