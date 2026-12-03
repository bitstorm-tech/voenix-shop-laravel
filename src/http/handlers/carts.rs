use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;
use crate::support::guest::GuestToken;
use crate::support::{cart, storefront};

/// Looking at a cart never issues a guest cookie: a passing visitor stays untracked.
pub async fn show(auth: Auth<User>, request: Request) -> laravel::Result<Page> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let cart = cart::view(&owner).await?;
    let articles = storefront::articles().await?;

    Ok(inertia::render("Shop/Cart", props! { cart, articles }))
}
