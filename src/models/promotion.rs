use laravel::auth::policy;
use laravel::db;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{DiscountType, PromotionRedemption, User};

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
    /// apply it now. A guest facing a per-user limit learns that a login is required even when
    /// the total limit is used up as well. Advisory: the redemption at payment decides.
    // shortcut: usage counts redemptions only; checkout reservations join the count when the checkout is ported.
    pub async fn applicable(
        code: &str,
        user_id: Option<i64>,
    ) -> laravel::Result<Result<Promotion, PromotionRejection>> {
        let code = code.trim();
        let Some(promotion) = Promotion::first_where(db::raw!("upper(coupon_code) = upper({code})")).await? else {
            return Ok(Err(PromotionRejection::InvalidCode));
        };
        let now = laravel::now().timestamp();
        let redemptions = || PromotionRedemption::query().filter(PromotionRedemption::promotion_id.eq(promotion.id));

        let rejection = if !promotion.is_active {
            Some(PromotionRejection::Inactive)
        } else if promotion.starts_at.as_ref().is_some_and(|starts_at| now < *starts_at) {
            Some(PromotionRejection::NotStarted)
        } else if promotion.ends_at.as_ref().is_some_and(|ends_at| now > *ends_at) {
            Some(PromotionRejection::Expired)
        } else if promotion.usage_limit_per_user.is_some() && user_id.is_none() {
            Some(PromotionRejection::LoginRequired)
        } else if let Some(limit) = promotion.usage_limit_total
            && redemptions().count().await? >= limit as u64
        {
            Some(PromotionRejection::TotalExhausted)
        } else if let (Some(limit), Some(user_id)) = (promotion.usage_limit_per_user, user_id)
            && redemptions()
                .filter(PromotionRedemption::user_id.eq(user_id))
                .count()
                .await?
                >= limit as u64
        {
            Some(PromotionRejection::PerUserExhausted)
        } else {
            None
        };

        Ok(rejection.map_or(Ok(promotion), Err))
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
