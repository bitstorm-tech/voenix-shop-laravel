use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::models::{PaymentStatus, RemoteState, ShippingCarrier};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ActorType {
    System,
    Customer,
    Admin,
    Supplier,
    Channel,
}

/// What made the shop ask Mollie about a payment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentCause {
    Webhook,
    Refresh,
    Reconciliation,
    /// An admin asked from the order's timeline; what it changed is recorded with them.
    AdminRecheck {
        admin_id: i64,
    },
}

/// An admin's status change by hand, with the reason the admin had to give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManualChange {
    pub admin_id: i64,
    pub note: String,
}

/// Who paid an order: the shop on a payment Mollie reported, the customer's free checkout, or an
/// admin by hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaidBy {
    Payment(PaymentCause),
    FreeOrder,
    Admin(ManualChange),
}

/// Who cancelled an order: the payment start Mollie refused, or an admin by hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CancelledBy {
    PaymentStartRefused,
    Admin(ManualChange),
}

/// The transitions an order's history records, each with the actor and details it was written
/// with. Details hold bounded values only, never provider text; only a manual change carries the
/// admin's free text, as the note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderEventKind {
    Placed,
    PaymentStarted {
        payment_id: i64,
    },
    PaymentStatusChanged {
        cause: PaymentCause,
        payment_id: i64,
        from: PaymentStatus,
        to: PaymentStatus,
    },
    PaymentRefunded {
        cause: PaymentCause,
        payment_id: i64,
        amount_cents: i64,
        total_refunded_cents: i64,
    },
    PaymentChargeback {
        cause: PaymentCause,
        payment_id: i64,
        amount_cents: i64,
        total_charged_back_cents: i64,
    },
    Paid(PaidBy),
    Cancelled(CancelledBy),
    /// A supplier or admin user, or the partner's channel, reported one job's package sent.
    JobShipped {
        actor: ActorType,
        actor_id: Option<i64>,
        job_id: i64,
        carrier: Option<ShippingCarrier>,
    },
    SpodRemoteStateChanged {
        job_id: i64,
        state: RemoteState,
    },
    /// An admin's decision on a quarantined SPOD job: `CREATED` or `NOT_CREATED`.
    SpodJobReleased {
        admin_id: i64,
        job_id: i64,
        decision: &'static str,
    },
}

/// One entry of an order's append-only history. Status columns are overwritten, so who or what
/// moved an order lives here. Each entry is written in the transaction of the transition it
/// describes and only when that transition changed something.
#[model]
pub struct OrderEvent {
    pub id: i64,
    pub order_id: i64,
    pub occurred_at: Timestamp,
    pub kind: String,
    pub actor_type: ActorType,
    pub actor_id: Option<i64>,
    pub cause: Option<String>,
    pub details: Option<Value>,
    /// The admin's reason for a manual status change; `None` on every other event.
    pub note: Option<String>,
}

impl PaymentCause {
    fn as_str(self) -> &'static str {
        match self {
            Self::Webhook => "WEBHOOK",
            Self::Refresh => "REFRESH",
            Self::Reconciliation => "RECONCILIATION",
            Self::AdminRecheck { .. } => "ADMIN_RECHECK",
        }
    }

    fn admin_id(self) -> Option<i64> {
        match self {
            Self::AdminRecheck { admin_id } => Some(admin_id),
            _ => None,
        }
    }
}

impl OrderEventKind {
    fn payment_cause(&self) -> Option<PaymentCause> {
        match *self {
            Self::PaymentStatusChanged { cause, .. }
            | Self::PaymentRefunded { cause, .. }
            | Self::PaymentChargeback { cause, .. }
            | Self::Paid(PaidBy::Payment(cause)) => Some(cause),
            _ => None,
        }
    }
}

impl OrderEvent {
    pub async fn record(order_id: i64, event: OrderEventKind) -> laravel::Result<OrderEvent> {
        let mut actor_id = event.payment_cause().and_then(PaymentCause::admin_id);
        let mut note = None;
        let (kind, actor_type, cause, details) = match event {
            OrderEventKind::Placed => ("ORDER_PLACED", ActorType::Customer, None, None),
            OrderEventKind::PaymentStarted { payment_id } => (
                "PAYMENT_STARTED",
                ActorType::Customer,
                None,
                Some(json!({ "payment_id": payment_id })),
            ),
            OrderEventKind::PaymentStatusChanged {
                cause,
                payment_id,
                from,
                to,
            } => (
                "PAYMENT_STATUS_CHANGED",
                ActorType::System,
                Some(cause.as_str()),
                Some(json!({ "payment_id": payment_id, "from": from, "to": to })),
            ),
            OrderEventKind::PaymentRefunded {
                cause,
                payment_id,
                amount_cents,
                total_refunded_cents,
            } => (
                "PAYMENT_REFUNDED",
                ActorType::System,
                Some(cause.as_str()),
                Some(json!({
                    "payment_id": payment_id,
                    "amount_cents": amount_cents,
                    "total_refunded_cents": total_refunded_cents,
                })),
            ),
            OrderEventKind::PaymentChargeback {
                cause,
                payment_id,
                amount_cents,
                total_charged_back_cents,
            } => (
                "PAYMENT_CHARGEBACK",
                ActorType::System,
                Some(cause.as_str()),
                Some(json!({
                    "payment_id": payment_id,
                    "amount_cents": amount_cents,
                    "total_charged_back_cents": total_charged_back_cents,
                })),
            ),
            OrderEventKind::Paid(PaidBy::Payment(cause)) => {
                ("ORDER_PAID", ActorType::System, Some(cause.as_str()), None)
            }
            OrderEventKind::Paid(PaidBy::FreeOrder) => ("ORDER_PAID", ActorType::Customer, Some("FREE_ORDER"), None),
            OrderEventKind::Paid(PaidBy::Admin(change)) => {
                (actor_id, note) = (Some(change.admin_id), Some(change.note));
                ("ORDER_PAID", ActorType::Admin, Some("MANUAL"), None)
            }
            OrderEventKind::Cancelled(CancelledBy::PaymentStartRefused) => (
                "ORDER_CANCELLED",
                ActorType::System,
                Some("PAYMENT_START_REFUSED"),
                None,
            ),
            OrderEventKind::Cancelled(CancelledBy::Admin(change)) => {
                (actor_id, note) = (Some(change.admin_id), Some(change.note));
                ("ORDER_CANCELLED", ActorType::Admin, Some("MANUAL"), None)
            }
            OrderEventKind::JobShipped {
                actor,
                actor_id: by,
                job_id,
                carrier,
            } => {
                actor_id = by;
                (
                    "JOB_SHIPPED",
                    actor,
                    None,
                    Some(json!({ "job_id": job_id, "carrier": carrier })),
                )
            }
            OrderEventKind::SpodRemoteStateChanged { job_id, state } => (
                "SPOD_REMOTE_STATE_CHANGED",
                ActorType::Channel,
                None,
                Some(json!({ "job_id": job_id, "state": state })),
            ),
            OrderEventKind::SpodJobReleased {
                admin_id,
                job_id,
                decision,
            } => {
                actor_id = Some(admin_id);
                (
                    "SPOD_JOB_RELEASED",
                    ActorType::Admin,
                    None,
                    Some(json!({ "job_id": job_id, "decision": decision })),
                )
            }
        };

        create!(OrderEvent {
            order_id,
            occurred_at: laravel::now(),
            kind,
            actor_type,
            actor_id,
            cause: cause.map(str::to_owned),
            details,
            note,
        })
        .await
    }
}
