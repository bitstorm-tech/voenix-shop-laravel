use laravel::inertia;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Order, OrderPolicy, PaymentCause, User};
use crate::support::payments;

/// Asks Mollie about the order's payment now, the way the webhook would have, and records what it
/// changed with the admin. The answer is flashed for the timeline, which reloads with the change.
pub async fn store(Authenticated(admin): Authenticated<User>, order: Order) -> laravel::Result<Redirect> {
    admin.authorize(OrderPolicy::manage, ()).await?;

    let cause = PaymentCause::AdminRecheck { admin_id: admin.id };
    match payments::refreshed(order.id, cause).await? {
        Some(payment_status) => {
            let status = Order::find_or_fail(order.id).await?.status;
            inertia::flash("recheck", json!({ "status": status, "payment_status": payment_status }))?;
        }
        None => inertia::flash("toast", "The order has no payment.")?,
    }

    Ok(Redirect::back())
}
