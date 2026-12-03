use laravel::auth::policy;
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
