use laravel::auth::Auth;
use laravel::http::Download;
use laravel::prelude::*;

use crate::models::{OrderStatus, User};
use crate::support::guest::GuestToken;
use crate::support::{invoice, orders};

/// The invoice of one paid order of the visitor, rendered afresh. An unpaid order is the same 404
/// as a foreign one.
pub async fn show(auth: Auth<User>, Params(order_id): Params<i64>, request: Request) -> laravel::Result<Download> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let order = orders::readable(&owner, order_id)
        .await?
        .filter(|order| order.status == OrderStatus::Paid)
        .ok_or_else(|| laravel::abort(404))?;

    Ok(Download::new(
        format!("Rechnung-Voenix-Shop-{order_id}.pdf"),
        invoice::render(&order).await?,
    ))
}
