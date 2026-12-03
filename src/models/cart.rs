use laravel::db::{self, Condition, values};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{CartItem, Promotion};

/// A cart is being filled until a checkout closes it; the next add then starts a new one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CartStatus {
    #[default]
    Active,
    CheckedOut,
}

/// Who a cart belongs to: the signed-in customer, otherwise the guest of the guest cookie. A login
/// moves no cart, so a browser that signed out never reaches the account's cart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CartOwner {
    pub user_id: Option<i64>,
    pub guest_token: String,
}

/// What a customer collects before the checkout. It carries one identity for life and at most one
/// promotion, whose discount is recalculated on every read.
#[model]
pub struct Cart {
    pub id: i64,
    pub user_id: Option<i64>,
    pub guest_token: Option<String>,
    #[default]
    pub status: CartStatus,
    pub promotion_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub promotion: BelongsTo<Option<Promotion>>,
    #[has_many]
    pub cart_items: HasMany<CartItem>,
}

impl Cart {
    /// The owner's active cart; reading never creates one.
    pub async fn active(owner: &CartOwner) -> laravel::Result<Option<Cart>> {
        Cart::query().filter(Self::of(owner)).first().await
    }

    /// The owner's active cart, locked until the transaction ends, so two requests of one
    /// customer queue up instead of interleaving.
    pub async fn lock_active(owner: &CartOwner) -> laravel::Result<Option<Cart>> {
        Cart::query().filter(Self::of(owner)).lock_for_update().first().await
    }

    /// The owner's active cart, created when there is none, and locked either way. A concurrent
    /// first add is ignored against the one-active-cart index and finds the winner's cart; only a
    /// checkout closing the cart in between makes the second attempt necessary.
    pub async fn lock_or_create(owner: &CartOwner) -> laravel::Result<Cart> {
        for _ in 0..2 {
            let now = laravel::now();
            db::table("carts")
                .insert_or_ignore([values! {
                    user_id: owner.user_id,
                    guest_token: owner.user_id.is_none().then(|| owner.guest_token.clone()),
                    status: CartStatus::Active,
                    created_at: now.clone(),
                    updated_at: now,
                }])
                .await?;
            if let Some(cart) = Self::lock_active(owner).await? {
                return Ok(cart);
            }
        }

        Err(laravel::abort_with(
            409,
            "The cart was checked out while it was changed.",
        ))
    }

    /// Marks the cart as changed by the operation that holds its lock.
    pub async fn touch(&self) -> laravel::Result<()> {
        update!(Cart::query().filter(Cart::id.eq(self.id)) { updated_at: laravel::now() }).await?;

        Ok(())
    }

    fn of(owner: &CartOwner) -> Condition {
        let identity = match owner.user_id {
            Some(user_id) => Self::user_id.eq(user_id),
            None => Self::guest_token.eq(&owner.guest_token),
        };

        identity & Self::status.eq(CartStatus::Active)
    }
}

#[factory(Cart)]
pub struct CartFactory;

impl CartFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Cart> {
        create!(Cart {
            guest_token: str::random(48),
        })
    }
}
