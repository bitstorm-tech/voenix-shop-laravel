use laravel::model::model;
use laravel::time::Timestamp;

/// The capacity of a coupon a cart holds while its checkout runs: counted next to redemptions, so
/// two customers cannot spend the last unit at once. A cart holds at most one. It has no expiry
/// and ends when the payment redeems it or the order lets it go.
#[model]
pub struct PromotionReservation {
    pub id: i64,
    pub promotion_id: i64,
    pub cart_id: i64,
    pub user_id: Option<i64>,
    pub created_at: Timestamp,
}

impl PromotionReservation {
    /// Gives the cart's hold back, in the caller's transaction. Idempotent, and without the
    /// promotion lock, because giving capacity back cannot overshoot a limit.
    pub async fn release(cart_id: i64) -> laravel::Result<()> {
        Self::query().filter(Self::cart_id.eq(cart_id)).delete().await?;

        Ok(())
    }

    pub async fn exists_for(promotion_id: i64, cart_id: i64) -> laravel::Result<bool> {
        Self::query()
            .filter(Self::promotion_id.eq(promotion_id) & Self::cart_id.eq(cart_id))
            .exists()
            .await
    }
}
