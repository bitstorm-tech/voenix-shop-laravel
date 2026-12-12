use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{User, Vat};

/// Whether the entered cents exclude VAT (`Net`) or include it (`Gross`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CalculationMode {
    Net,
    Gross,
}

/// Which purchase input drives the cost: fixed cents or a percentage of the purchase price.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PurchaseActiveRow {
    Cost,
    CostPercent,
}

/// Which sales input drives the total: a fixed margin, a margin percentage, or the total itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SalesActiveRow {
    Margin,
    MarginPercent,
    Total,
}

/// A percentage of the regular gross sales total, or a fixed amount of whole cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DiscountType {
    Percentage,
    FixedAmount,
}

/// The inputs a price is calculated from. The amounts are never stored: they follow from the
/// inputs and the current VAT rates (`support::pricing::calculate`).
#[model]
pub struct Price {
    pub id: i64,
    pub purchase_vat_id: i64,
    pub purchase_calculation_mode: CalculationMode,
    pub purchase_active_row: PurchaseActiveRow,
    pub purchase_price_input_cents: i32,
    pub purchase_cost_input_cents: i32,
    pub purchase_cost_percent: Decimal,
    pub sales_vat_id: i64,
    pub sales_calculation_mode: CalculationMode,
    pub sales_active_row: SalesActiveRow,
    pub sales_margin_input_cents: i32,
    pub sales_margin_percent: Decimal,
    pub sales_total_input_cents: i32,
    pub discount_type: Option<DiscountType>,
    pub discount_value: Option<Decimal>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "purchase_vat_id")]
    pub purchase_vat: BelongsTo<Vat>,
    #[belongs_to(foreign_key = "sales_vat_id")]
    pub sales_vat: BelongsTo<Vat>,
}

pub struct PricePolicy;

#[policy]
impl PricePolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Price)]
pub struct PriceFactory;

impl PriceFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Price> {
        create!(Price {
            purchase_vat: Vat::factory(),
            purchase_calculation_mode: CalculationMode::Net,
            purchase_active_row: PurchaseActiveRow::Cost,
            purchase_price_input_cents: 1000,
            purchase_cost_input_cents: 0,
            purchase_cost_percent: Decimal::from(0),
            sales_vat: Vat::factory(),
            sales_calculation_mode: CalculationMode::Gross,
            sales_active_row: SalesActiveRow::Total,
            sales_margin_input_cents: 0,
            sales_margin_percent: Decimal::from(0),
            sales_total_input_cents: 2000,
        })
    }
}
