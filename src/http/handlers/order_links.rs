use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::support::orders;

/// The permanent link from the confirmation mail: one order, read-only, without any session. Every
/// miss is the same page, so a token cannot be probed. The token is a bearer credential, so the
/// page sends no referrer and is never cached.
pub async fn show(Params(token): Params<String>) -> laravel::Result<Response> {
    let order = match orders::by_access_token(&token).await? {
        Some(order) => Some(orders::view(order).await?),
        None => None,
    };

    head::merge(Head::new().title("Deine Bestellung"));

    Ok(inertia::render("Shop/OrderLink", props! { order })
        .into_response()
        .with_headers([("referrer-policy", "no-referrer"), ("cache-control", "no-store")]))
}
