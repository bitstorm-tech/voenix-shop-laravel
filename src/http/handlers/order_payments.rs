use laravel::auth::Auth;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{OrderStatus, User};
use crate::support::checkout::{self, Outcome};
use crate::support::guest::GuestToken;
use crate::support::orders;

/// Starts the payment of a placed order again, for instance after the first one expired. The order
/// stays pending when Mollie refuses, because its cart is already closed. A foreign order is a 404.
pub async fn store(auth: Auth<User>, Params(order_id): Params<i64>, request: Request) -> laravel::Result<Response> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let order = orders::readable(&owner, order_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    match order.status {
        OrderStatus::Paid => invalid!(checkout => "ORDER_ALREADY_PAID"),
        OrderStatus::Cancelled => invalid!(checkout => "ORDER_NOT_PAYABLE"),
        OrderStatus::Pending if order.total_cents <= 0 => invalid!(checkout => "ORDER_NOT_PAYABLE"),
        OrderStatus::Pending => {}
    }
    tracing::info!(order_id, "Retrying payment for order");

    Ok(match checkout::pay(&order, false).await? {
        Outcome::Pay(url) => inertia::location(&url)?.into_response(),
        Outcome::Settled(_) => Redirect::back().into_response(),
    })
}
