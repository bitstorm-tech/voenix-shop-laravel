use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;
use crate::support::guest::GuestToken;
use crate::support::orders;

/// The visitor's order history; a guest sees the orders placed under their guest cookie.
pub async fn index(auth: Auth<User>, request: Request) -> laravel::Result<Page> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let orders = orders::history(&owner).await?;

    head::merge(Head::new().title("Meine Bestellungen"));

    Ok(inertia::render("Shop/Orders", props! { orders }))
}
