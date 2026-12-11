use laravel::auth::policy;
use laravel::db::{self, Condition};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::mail::OrderConfirmation;
use crate::models::{
    CancelledBy, Cart, CartOwner, MailKind, OrderEvent, OrderEventKind, OrderItem, OutboxMail, PaidBy, Payment,
    ProductionRequest, Promotion, PromotionReservation, User,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderStatus {
    #[default]
    Pending,
    Paid,
    Cancelled,
}

/// A postal address as an order keeps it; street and house number stay two fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, db::Embed)]
pub struct OrderAddress {
    pub first_name: String,
    pub last_name: String,
    pub street: String,
    pub house_number: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
}

/// What a customer bought, as they saw it: addresses, amounts and lines are snapshots taken at the
/// checkout, never a live view. `total = subtotal + shipping - discount` holds in the database. The
/// access token is the bearer credential of the permanent link in the confirmation mail, so it
/// never leaves the server in an answer.
#[model]
pub struct Order {
    pub id: i64,
    pub cart_id: i64,
    pub user_id: Option<i64>,
    #[serde(skip)]
    pub guest_token: Option<String>,
    pub promotion_id: Option<i64>,
    #[serde(skip)]
    pub access_token: String,
    #[default]
    pub status: OrderStatus,
    #[embed(prefix = "shipping")]
    pub shipping_address: OrderAddress,
    #[embed(prefix = "billing")]
    pub billing_address: OrderAddress,
    pub email: String,
    pub phone: Option<String>,
    pub subtotal_cents: i64,
    pub shipping_cost_cents: i64,
    pub discount_cents: i64,
    pub total_cents: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub cart: BelongsTo<Cart>,
    #[has_many]
    pub order_items: HasMany<OrderItem>,
    #[has_many]
    pub payments: HasMany<Payment>,
}

/// What the paid transition did; only `Paid` changed anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaidOutcome {
    Paid,
    AlreadyPaid,
    Cancelled,
    NotFound,
}

impl Order {
    /// The orders a visitor may read: the signed-in customer's, and those the guest token placed
    /// while they belong to no account. A signed-in checkout keeps the browser's guest token too, so
    /// without the second half the token left behind after a logout would open the account's orders.
    pub fn readable_by(owner: &CartOwner) -> Condition {
        let by_guest = Self::user_id.is_null() & Self::guest_token.eq(&owner.guest_token);
        match owner.user_id {
            Some(user_id) => Self::user_id.eq(user_id) | by_guest,
            None => by_guest,
        }
    }

    /// The cart's order unless it was cancelled; the caller holds the cart lock, so it is exact.
    pub async fn live_of_cart(cart_id: i64) -> laravel::Result<Option<Order>> {
        Self::first_where(Self::cart_id.eq(cart_id) & Self::status.ne(OrderStatus::Cancelled)).await
    }

    /// The order, locked until the transaction ends. Every status change takes this lock before it
    /// reads the status it decides from. `NO KEY UPDATE`, because each history insert takes a key
    /// share lock on its order, which a plain `FOR UPDATE` would conflict with...
    pub async fn lock(id: i64) -> laravel::Result<Option<Order>> {
        let locked = db::query!("SELECT id FROM orders WHERE id = {id} FOR NO KEY UPDATE")
            .scalar::<i64>()
            .await?;
        match locked {
            Some(id) => Self::find(id).await,
            None => Ok(None),
        }
    }

    pub fn new_access_token() -> String {
        str::random(43)
    }

    /// The paid transition, in the caller's transaction: the promotion is redeemed, the order
    /// becomes `PAID`, its history says who paid, its production is requested and its confirmation
    /// mail is written to the outbox, so an aborted payment never sends one. Everything commits together, and a
    /// second call finds the order paid and does nothing. A redemption the promotion refuses (its
    /// limit ran out while the customer paid) does not stop the order: the money has moved.
    pub async fn mark_paid(id: i64, paid_by: PaidBy) -> laravel::Result<PaidOutcome> {
        let Some(mut order) = Self::lock(id).await? else {
            return Ok(PaidOutcome::NotFound);
        };
        match order.status {
            OrderStatus::Paid => return Ok(PaidOutcome::AlreadyPaid),
            OrderStatus::Cancelled => return Ok(PaidOutcome::Cancelled),
            OrderStatus::Pending => {}
        }
        if let Some(promotion_id) = order.promotion_id
            && let Err(rejection) = Promotion::redeem(promotion_id, order.id, order.cart_id, order.user_id).await?
        {
            tracing::warn!(
                order_id = id,
                reason = rejection.code(),
                "The order was paid without redeeming its promotion"
            );
        }
        update!(order {
            status: OrderStatus::Paid
        })
        .await?;
        OrderEvent::record(id, OrderEventKind::Paid(paid_by)).await?;
        ProductionRequest::request(id).await?;
        let items = OrderItem::query()
            .filter(OrderItem::order_id.eq(id))
            .order_by(OrderItem::position)
            .get()
            .await?;
        OutboxMail::enqueue(
            MailKind::OrderConfirmation,
            [(
                order.email.as_str(),
                format!(
                    "{} {}",
                    order.shipping_address.first_name, order.shipping_address.last_name
                ),
            )],
            Some(id),
            OrderConfirmation::new(&order, &items)?,
        )
        .await?;
        tracing::info!(order_id = id, "Order marked as PAID");

        Ok(PaidOutcome::Paid)
    }

    /// Cancels an order in the caller's transaction: it frees the cart, and a pending order's coupon
    /// capacity. Two callers: the payment start when Mollie refuses to create a payment, which
    /// already holds the order lock, and an admin by hand. Only the admin takes a paid order back:
    /// its production stops, while the redemption and the money stay (a refund is done in Mollie).
    /// Answers whether the order was cancelled now.
    pub async fn cancel(id: i64, by: CancelledBy) -> laravel::Result<bool> {
        let Some(mut order) = Self::lock(id).await? else {
            return Ok(false);
        };
        match (order.status, &by) {
            (OrderStatus::Pending, _) if order.promotion_id.is_some() => {
                PromotionReservation::release(order.cart_id).await?;
            }
            (OrderStatus::Pending, _) => {}
            (OrderStatus::Paid, CancelledBy::Admin(_)) => ProductionRequest::cancel(id).await?,
            (status, _) => {
                tracing::warn!(order_id = id, ?status, "The cancellation changed nothing");
                return Ok(false);
            }
        }
        update!(order {
            status: OrderStatus::Cancelled
        })
        .await?;
        OrderEvent::record(id, OrderEventKind::Cancelled(by)).await?;
        tracing::info!(order_id = id, "Order cancelled");

        Ok(true)
    }

    /// A payment ended for good while the order stays `PENDING`, so the customer may pay again:
    /// the coupon capacity the cart holds goes back. The order lock keeps the release from
    /// overtaking a running confirmation whose redemption is about to consume the reservation.
    pub async fn payment_ended(id: i64) -> laravel::Result<()> {
        if let Some(order) = Self::lock(id).await?
            && order.promotion_id.is_some()
        {
            PromotionReservation::release(order.cart_id).await?;
        }

        Ok(())
    }
}

pub struct OrderPolicy;

#[policy]
impl OrderPolicy {
    /// Every order with its customer's contact data, payments and history.
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Order)]
pub struct OrderFactory;

impl OrderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Order> {
        let address = OrderAddress {
            first_name: "Ada".to_owned(),
            last_name: "Lovelace".to_owned(),
            street: "Musterweg".to_owned(),
            house_number: "12a".to_owned(),
            postal_code: "80331".to_owned(),
            city: "München".to_owned(),
            country: "DE".to_owned(),
        };

        create!(Order {
            cart: Cart::factory(),
            guest_token: str::random(48),
            access_token: Order::new_access_token(),
            shipping_address: address.clone(),
            billing_address: address,
            email: fake.email(),
            subtotal_cents: 1990,
            shipping_cost_cents: 490,
            discount_cents: 0,
            total_cents: 2480,
        })
    }
}
