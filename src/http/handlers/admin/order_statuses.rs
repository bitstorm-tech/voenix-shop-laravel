use laravel::db;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::models::{CancelledBy, ManualChange, Order, OrderPolicy, PaidBy, PaidOutcome, Payment, User};
use crate::support::mollie;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ManualStatus {
    Paid,
    Cancelled,
}

/// The reason is mandatory: the change overrides what the payment and the shop decided.
#[laravel::input]
#[validate(authorize(OrderPolicy::manage))]
pub struct StatusChange {
    pub status: ManualStatus,
    #[validate(required, max_length(1000), label = "reason")]
    pub note: String,
}

/// An admin moves an order by hand: `PENDING` to `PAID` runs the paid transition (redemption,
/// production request, confirmation mail), `PENDING` or `PAID` to `CANCELLED` the cancellation (a
/// paid order's production stops, the money stays). A payment still under way is cancelled at
/// Mollie after the commit, so the customer pays neither twice nor for a cancelled order; whether
/// that worked is flashed for the timeline, `null` when no payment was under way.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    order: Order,
    Valid(input): Valid<StatusChange>,
) -> laravel::Result<Redirect> {
    let change = ManualChange {
        admin_id: admin.id,
        note: input.note,
    };
    let moved = db::transaction(async |_| {
        let moved = match input.status {
            ManualStatus::Paid => Order::mark_paid(order.id, PaidBy::Admin(change.clone())).await? == PaidOutcome::Paid,
            ManualStatus::Cancelled => Order::cancel(order.id, CancelledBy::Admin(change.clone())).await?,
        };
        match moved {
            true => Ok(Some(Payment::live_of(order.id).await?)),
            false => Ok(None),
        }
    })
    .await?;
    let Some(live) = moved else {
        invalid!(status => "The order cannot move to this status.");
    };

    let payment_cancelled = match live.filter(|payment| payment.status.is_under_way()) {
        Some(payment) => {
            let cancelled = mollie::cancel(&payment.mollie_payment_id).await;
            if !cancelled {
                tracing::warn!(
                    order_id = order.id,
                    "An unused payment could not be cancelled at Mollie: it may stay open"
                );
            }
            Some(cancelled)
        }
        None => None,
    };
    inertia::flash(
        "status_change",
        json!({ "status": input.status, "payment_cancelled": payment_cancelled }),
    )?;

    Ok(Redirect::back())
}
