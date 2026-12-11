use laravel::inertia::{self, Page, props};

use crate::support::storefront;

/// The one product listing; the page narrows it by category, subcategory and article type.
pub async fn index() -> Page {
    inertia::render(
        "Shop/Products",
        props! {
            articles => inertia::lazy(storefront::articles),
        },
    )
}
