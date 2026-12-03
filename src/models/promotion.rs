use laravel::auth::policy;
use laravel::db::{self, values};
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{DiscountType, PromotionRedemption, PromotionReservation, User};

/// A coupon code customers apply for a discount: a percentage of at most 100 with two decimals,
/// or a fixed amount of whole cents. Codes are unique regardless of case. Once redeemed, a
/// promotion is locked: only its active state may change, and it can no longer be deleted.
#[model]
pub struct Promotion {
    pub id: i64,
    pub name: String,
    pub coupon_code: String,
    pub discount_type: DiscountType,
    pub discount_value: Decimal,
    pub starts_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    pub usage_limit_total: Option<i32>,
    pub usage_limit_per_user: Option<i32>,
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub redemptions: HasMany<PromotionRedemption>,
}

/// Why a customer-entered code cannot be applied. The storefront shows a message per code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromotionRejection {
    InvalidCode,
    Inactive,
    NotStarted,
    Expired,
    LoginRequired,
    TotalExhausted,
    PerUserExhausted,
}

impl PromotionRejection {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidCode => "PROMOTION_INVALID_CODE",
            Self::Inactive => "PROMOTION_INACTIVE",
            Self::NotStarted => "PROMOTION_NOT_STARTED",
            Self::Expired => "PROMOTION_EXPIRED",
            Self::LoginRequired => "PROMOTION_LOGIN_REQUIRED",
            Self::TotalExhausted => "PROMOTION_TOTAL_EXHAUSTED",
            Self::PerUserExhausted => "PROMOTION_PER_USER_EXHAUSTED",
        }
    }
}

impl Promotion {
    /// The promotion a customer-entered code (trimmed, case-insensitive) names, if `user_id` may
    /// apply it to the cart now. The cart's own reservation does not count, so the cart holding the
    /// last unit may re-apply its code. Advisory: the reservation and the redemption decide.
    pub async fn applicable(
        code: &str,
        cart_id: i64,
        user_id: Option<i64>,
    ) -> laravel::Result<Result<Promotion, PromotionRejection>> {
        let code = code.trim();
        let Some(promotion) = Promotion::first_where(db::raw!("upper(coupon_code) = upper({code})")).await? else {
            return Ok(Err(PromotionRejection::InvalidCode));
        };
        let rejection = match promotion.unavailability() {
            Some(rejection) => Some(rejection),
            None => promotion.usage_rejection(cart_id, user_id).await?,
        };

        Ok(rejection.map_or(Ok(promotion), Err))
    }

    /// Holds a unit of the promotion for the cart in the caller's transaction, under the promotion
    /// lock, re-checking everything `applicable` checks. Reserving again keeps the one row.
    pub async fn reserve(
        id: i64,
        cart_id: i64,
        user_id: Option<i64>,
    ) -> laravel::Result<Result<(), PromotionRejection>> {
        let Some(promotion) = Self::locked(id).await? else {
            return Ok(Err(PromotionRejection::InvalidCode));
        };
        let rejection = match promotion.unavailability() {
            Some(rejection) => Some(rejection),
            None => promotion.usage_rejection(cart_id, user_id).await?,
        };
        if let Some(rejection) = rejection {
            return Ok(Err(rejection));
        }
        db::table("promotion_reservations")
            .upsert(
                [values! { promotion_id: id, cart_id: cart_id, user_id: user_id, created_at: laravel::now() }],
                ["cart_id"],
                ["promotion_id", "user_id", "created_at"],
            )
            .await?;

        Ok(Ok(()))
    }

    /// Records the order's redemption in the caller's transaction (the paid transition) and consumes
    /// the cart's reservation. Only the usage limits are re-checked: a promotion that expired while
    /// the customer paid is still redeemed.
    pub async fn redeem(
        id: i64,
        order_id: i64,
        cart_id: i64,
        user_id: Option<i64>,
    ) -> laravel::Result<Result<(), PromotionRejection>> {
        let Some(promotion) = Self::locked(id).await? else {
            return Ok(Err(PromotionRejection::InvalidCode));
        };
        if let Some(rejection) = promotion.usage_rejection(cart_id, user_id).await? {
            return Ok(Err(rejection));
        }
        create!(PromotionRedemption {
            promotion_id: id,
            order_id,
            user_id,
            redeemed_at: laravel::now(),
        })
        .await?;
        PromotionReservation::release(cart_id).await?;

        Ok(Ok(()))
    }

    async fn locked(id: i64) -> laravel::Result<Option<Promotion>> {
        Promotion::query()
            .filter(Promotion::id.eq(id))
            .lock_for_update()
            .first()
            .await
    }

    /// Switched off or outside its window; both boundaries belong to the window.
    fn unavailability(&self) -> Option<PromotionRejection> {
        let now = laravel::now().timestamp();
        if !self.is_active {
            Some(PromotionRejection::Inactive)
        } else if self.starts_at.as_ref().is_some_and(|starts_at| now < *starts_at) {
            Some(PromotionRejection::NotStarted)
        } else if self.ends_at.as_ref().is_some_and(|ends_at| now > *ends_at) {
            Some(PromotionRejection::Expired)
        } else {
            None
        }
    }

    /// Usage is the redemptions plus the reservations of every other cart. A guest facing a
    /// per-user limit learns that a login is required even when the total limit is used up too.
    async fn usage_rejection(&self, cart_id: i64, user_id: Option<i64>) -> laravel::Result<Option<PromotionRejection>> {
        if self.usage_limit_per_user.is_some() && user_id.is_none() {
            return Ok(Some(PromotionRejection::LoginRequired));
        }
        if let Some(limit) = self.usage_limit_total
            && self.usage(cart_id, None).await? >= i64::from(limit)
        {
            return Ok(Some(PromotionRejection::TotalExhausted));
        }
        if let (Some(limit), Some(user_id)) = (self.usage_limit_per_user, user_id)
            && self.usage(cart_id, Some(user_id)).await? >= i64::from(limit)
        {
            return Ok(Some(PromotionRejection::PerUserExhausted));
        }

        Ok(None)
    }

    async fn usage(&self, cart_id: i64, user_id: Option<i64>) -> laravel::Result<i64> {
        let mut redemptions = PromotionRedemption::query().filter(PromotionRedemption::promotion_id.eq(self.id));
        let mut reservations = PromotionReservation::query()
            .filter(PromotionReservation::promotion_id.eq(self.id) & PromotionReservation::cart_id.ne(cart_id));
        if let Some(user_id) = user_id {
            redemptions = redemptions.filter(PromotionRedemption::user_id.eq(user_id));
            reservations = reservations.filter(PromotionReservation::user_id.eq(user_id));
        }

        Ok((redemptions.count().await? + reservations.count().await?) as i64)
    }
}

pub struct PromotionPolicy;

#[policy]
impl PromotionPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Promotion)]
pub struct PromotionFactory;

impl PromotionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Promotion> {
        create!(Promotion {
            name: fake.unique().word(),
            coupon_code: fake.unique().word(),
            discount_type: DiscountType::Percentage,
            discount_value: Decimal::from(10),
            is_active: true,
        })
    }
}
