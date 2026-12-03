use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Promotion;

/// One paid order's use of a promotion's coupon code.
#[model]
pub struct PromotionRedemption {
    pub id: i64,
    pub promotion_id: i64,
    pub user_id: Option<i64>,
    pub redeemed_at: Timestamp,

    #[belongs_to]
    pub promotion: BelongsTo<Promotion>,
}

#[factory(PromotionRedemption)]
pub struct PromotionRedemptionFactory;

impl PromotionRedemptionFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<PromotionRedemption> {
        create!(PromotionRedemption {
            promotion: Promotion::factory(),
            redeemed_at: laravel::now(),
        })
    }
}
