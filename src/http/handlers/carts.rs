use laravel::auth::Auth;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Cart, CartItem, User};
use crate::support::guest::GuestToken;
use crate::support::{cart, storefront};

/// Looking at a cart never issues a guest cookie: a passing visitor stays untracked.
pub async fn show(auth: Auth<User>, request: Request) -> laravel::Result<Page> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let cart = cart::view(&owner).await?;
    let articles = storefront::articles().await?;

    Ok(inertia::render("Shop/Cart", props! { cart, articles }))
}

/// Empties the active cart; an applied promotion stays for the next add.
pub async fn destroy(auth: Auth<User>, request: Request) -> laravel::Result<Redirect> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);

    db::transaction(async |_| {
        let Some(cart) = Cart::lock_active(&owner).await? else {
            return Ok(());
        };
        CartItem::query().filter(CartItem::cart_id.eq(cart.id)).delete().await?;
        cart.touch().await
    })
    .await?;

    Ok(Redirect::back())
}
