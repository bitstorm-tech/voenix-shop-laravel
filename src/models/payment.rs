use std::collections::HashMap;

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Order;

/// Where a payment stands, in Mollie's seven words. `CANCELED` has one L: Mollie cancelled a
/// payment, while an order the shop gave up is `CANCELLED`. A cancelled payment leaves its order
/// pending, so the two words must never be unified.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaymentStatus {
    Open,
    Pending,
    Authorized,
    Paid,
    Failed,
    Canceled,
    Expired,
}

impl PaymentStatus {
    /// Whether the payment still occupies its order's one live slot; an ended one frees it.
    pub fn is_live(self) -> bool {
        !matches!(self, Self::Failed | Self::Canceled | Self::Expired)
    }

    /// Whether the payment can still move: the customer has neither paid nor has it ended. Only
    /// these are asked about and written over, so a late answer never takes a paid payment back.
    pub fn is_under_way(self) -> bool {
        matches!(self, Self::Open | Self::Pending | Self::Authorized)
    }
}

/// One attempt at collecting an order's money through Mollie. An order may have several; at most
/// one of them is live. `amount_cents` is what the shop asked for, and a paid answer is only
/// trusted with exactly that amount.
#[model]
pub struct Payment {
    pub id: i64,
    pub order_id: i64,
    pub mollie_payment_id: String,
    pub status: PaymentStatus,
    pub amount_cents: i64,
    pub checkout_url: String,
    #[default]
    pub refunded_amount_cents: i64,
    #[default]
    pub charged_back_amount_cents: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}

/// What Mollie newly reported as refunded or charged back on a paid payment, in cents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaymentAdjustments {
    pub refunded: i64,
    pub total_refunded: i64,
    pub charged_back: i64,
    pub total_charged_back: i64,
}

impl Payment {
    /// The payment that is each order's payment: the live one if there is one, otherwise the last
    /// attempt, so an order whose only payment expired still answers `EXPIRED`.
    pub async fn current_of(order_ids: &[i64]) -> laravel::Result<HashMap<i64, Payment>> {
        let payments = Payment::query()
            .filter(Payment::order_id.is_in(order_ids))
            .order_by(Payment::id)
            .get()
            .await?;
        let mut current = HashMap::new();
        for payment in payments {
            let kept_is_live = current
                .get(&payment.order_id)
                .is_some_and(|kept: &Payment| kept.status.is_live());
            if !kept_is_live {
                current.insert(payment.order_id, payment);
            }
        }

        Ok(current)
    }

    pub async fn live_of(order_id: i64) -> laravel::Result<Option<Payment>> {
        Payment::query()
            .filter(Payment::order_id.eq(order_id))
            .filter(Payment::status.is_not_in([PaymentStatus::Failed, PaymentStatus::Canceled, PaymentStatus::Expired]))
            .first()
            .await
    }

    /// Writes a reported status over a payment that is still under way, forward only, and answers
    /// the locked previous status when the row really changed. Two reports of one change queue on
    /// the row lock, and the second finds nothing to do.
    pub async fn move_status(id: i64, status: PaymentStatus) -> laravel::Result<Option<PaymentStatus>> {
        let mut payment = Self::locked(id).await?;
        let previous = payment.status;
        if previous == status || !previous.is_under_way() {
            return Ok(None);
        }
        update!(payment { status }).await?;

        Ok(Some(previous))
    }

    /// Stores the cumulative refunded and charged-back amounts Mollie reports on a paid payment and
    /// answers what grew; amounts only ever grow, so a delayed answer changes nothing.
    pub async fn record_adjustments(
        id: i64,
        refunded_cents: i64,
        charged_back_cents: i64,
    ) -> laravel::Result<PaymentAdjustments> {
        let mut payment = Self::locked(id).await?;
        let adjustments = if payment.status == PaymentStatus::Paid {
            let refunded = (refunded_cents - payment.refunded_amount_cents).max(0);
            let charged_back = (charged_back_cents - payment.charged_back_amount_cents).max(0);
            PaymentAdjustments {
                refunded,
                total_refunded: payment.refunded_amount_cents + refunded,
                charged_back,
                total_charged_back: payment.charged_back_amount_cents + charged_back,
            }
        } else {
            PaymentAdjustments {
                total_refunded: payment.refunded_amount_cents,
                total_charged_back: payment.charged_back_amount_cents,
                ..PaymentAdjustments::default()
            }
        };
        if adjustments.refunded > 0 || adjustments.charged_back > 0 {
            update!(payment {
                refunded_amount_cents: adjustments.total_refunded,
                charged_back_amount_cents: adjustments.total_charged_back,
            })
            .await?;
        }

        Ok(adjustments)
    }

    async fn locked(id: i64) -> laravel::Result<Payment> {
        Payment::query()
            .filter(Payment::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }
}

#[factory(Payment)]
pub struct PaymentFactory;

impl PaymentFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Payment> {
        let mollie_payment_id = format!("tr_{}", str::random(10));

        create!(Payment {
            order: Order::factory(),
            checkout_url: format!("https://www.mollie.com/checkout/select-method/{mollie_payment_id}"),
            mollie_payment_id,
            status: PaymentStatus::Open,
            amount_cents: 2480,
        })
    }
}
