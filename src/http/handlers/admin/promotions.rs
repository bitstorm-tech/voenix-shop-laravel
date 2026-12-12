use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::models::{DiscountType, Promotion, PromotionPolicy, User};
use crate::support::constraints;

#[laravel::input(fills = Promotion)]
#[validate(authorize(PromotionPolicy::manage))]
#[derive(schemars::JsonSchema)]
#[schemars(extend("oneOf" = crate::support::pricing::discount_options()))]
pub struct PromotionInput {
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
    #[validate(required, max_length(64))]
    #[schemars(length(min = 1, max = 64))]
    pub coupon_code: String,
    pub discount_type: DiscountType,
    #[validate(required, decimal(0, 2), between(0.01, 9_999_999_999))]
    #[schemars(with = "serde_json::Number", extend("multipleOf" = 0.01), range(min = 0.01, max = 9_999_999_999i64))]
    pub discount_value: Decimal,
    #[schemars(with = "Option<String>", extend("format" = "date-time"))]
    pub starts_at: Option<Timestamp>,
    #[schemars(with = "Option<String>", extend("format" = "date-time"))]
    pub ends_at: Option<Timestamp>,
    #[validate(min_value(1))]
    #[schemars(range(min = 1))]
    pub usage_limit_total: Option<i32>,
    #[validate(min_value(1))]
    #[schemars(range(min = 1))]
    pub usage_limit_per_user: Option<i32>,
    #[serde(default)]
    pub is_active: bool,
}

impl PromotionInput {
    fn ensure_consistent(&self) -> laravel::Result<()> {
        if let (Some(starts_at), Some(ends_at)) = (self.starts_at, self.ends_at)
            && starts_at > ends_at
        {
            invalid!(ends_at => "The end must not be before the start.");
        }

        match self.discount_type {
            DiscountType::Percentage if self.discount_value > Decimal::from(100) => {
                invalid!(discount_value => "A percentage discount must be at most 100.");
            }
            DiscountType::FixedAmount if !self.discount_value.is_integer() => {
                invalid!(discount_value => "A fixed discount must be whole cents.");
            }
            _ => Ok(()),
        }
    }

    fn changes_only_activation_of(&self, promotion: &Promotion) -> bool {
        self.name == promotion.name
            && self.coupon_code == promotion.coupon_code
            && self.discount_type == promotion.discount_type
            && self.discount_value == promotion.discount_value
            && self.starts_at == promotion.starts_at
            && self.ends_at == promotion.ends_at
            && self.usage_limit_total == promotion.usage_limit_total
            && self.usage_limit_per_user == promotion.usage_limit_per_user
    }
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PromotionPolicy::manage, ()).await?;

    let promotions = Promotion::query()
        .with_count(Promotion::redemptions)
        .order_by(Promotion::name)
        .order_by(Promotion::id)
        .get()
        .await?;

    head::merge(Head::new().title("Promotions"));

    Ok(inertia::render("Admin/Promotions/Index", props! { promotions }))
}

pub async fn store(Valid(input): Valid<PromotionInput>) -> laravel::Result<Redirect> {
    input.ensure_consistent()?;

    let promotion = or_taken(create!(Promotion { ..input }).await)?;

    inertia::flash("toast", format!("{} was created.", promotion.name))?;

    Ok(redirect!(index))
}

pub async fn update(promotion: Promotion, Valid(input): Valid<PromotionInput>) -> laravel::Result<Redirect> {
    input.ensure_consistent()?;

    // The lock comes before the redemption check, so a racing redemption either counts or waits...
    let promotion = or_taken(
        db::transaction(async |_| {
            let mut promotion = Promotion::query()
                .filter(Promotion::id.eq(promotion.id))
                .lock_for_update()
                .first_or_fail()
                .await?;

            if !promotion.redemptions().exists().await? {
                update!(promotion { ..input }).await?;
            } else if input.changes_only_activation_of(&promotion) {
                update!(promotion {
                    is_active: input.is_active
                })
                .await?;
            } else {
                invalid!(promotion => "This Promotion has redemptions and is locked.");
            }

            Ok(promotion)
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} was saved.", promotion.name))?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, promotion: Promotion) -> laravel::Result<Redirect> {
    user.authorize(PromotionPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", promotion.name);
    match promotion.delete().await {
        Err(error) if constraints::is_foreign_key_violation(&error) => {
            invalid!(promotion => "This Promotion has been redeemed and can no longer be deleted.")
        }
        result => result?,
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}

fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(coupon_code => "A Promotion with this Promotion Code already exists.")
        }
        result => result,
    }
}
