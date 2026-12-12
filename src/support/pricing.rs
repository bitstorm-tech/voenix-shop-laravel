use std::collections::HashMap;
use std::ops::{Add, Sub};

use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;

use crate::models::{CalculationMode, DiscountType, Price, PricePolicy, PurchaseActiveRow, SalesActiveRow, Vat};

/// Everything a price is calculated from, and exactly what a `Price` row stores. Percentages have
/// at most two decimals; a discount is the pair of type and value, or neither.
#[laravel::input(fills = Price)]
#[validate(authorize(PricePolicy::manage))]
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(extend("oneOf" = discount_options()))]
pub struct PriceInput {
    #[validate(required, exists(Vat::id))]
    pub purchase_vat_id: i64,
    pub purchase_calculation_mode: CalculationMode,
    pub purchase_active_row: PurchaseActiveRow,
    #[validate(required, min_value(0))]
    #[schemars(range(min = 0))]
    pub purchase_price_input_cents: i32,
    #[validate(required, min_value(0))]
    #[schemars(range(min = 0))]
    pub purchase_cost_input_cents: i32,
    #[validate(required, decimal(0, 2), between(0, 9999.99))]
    #[schemars(with = "serde_json::Number", extend("multipleOf" = 0.01), range(min = 0, max = 9999.99))]
    pub purchase_cost_percent: Decimal,
    #[validate(required, exists(Vat::id))]
    pub sales_vat_id: i64,
    pub sales_calculation_mode: CalculationMode,
    pub sales_active_row: SalesActiveRow,
    #[validate(required)]
    pub sales_margin_input_cents: i32,
    #[validate(required, decimal(0, 2), between(-9999.99, 9999.99))]
    #[schemars(with = "serde_json::Number", extend("multipleOf" = 0.01), range(min = -9999.99, max = 9999.99))]
    pub sales_margin_percent: Decimal,
    #[validate(required, min_value(0))]
    #[schemars(range(min = 0))]
    pub sales_total_input_cents: i32,
    #[validate(required_with(discount_value))]
    pub discount_type: Option<DiscountType>,
    #[validate(required_with(discount_type), decimal(0, 2), min_value(0.01))]
    #[schemars(with = "Option<serde_json::Number>", extend("multipleOf" = 0.01), range(min = 0.01))]
    pub discount_value: Option<Decimal>,
}

/// Prices can omit the pair. Promotions make both fields mandatory in their own schema.
pub(crate) fn discount_options() -> serde_json::Value {
    serde_json::json!([
        {
            "properties": { "discount_type": { "type": "null" }, "discount_value": { "type": "null" } }
        },
        {
            "required": ["discount_type", "discount_value"],
            "properties": {
                "discount_type": { "const": DiscountType::Percentage },
                "discount_value": { "type": "number", "maximum": 100 }
            }
        },
        {
            "required": ["discount_type", "discount_value"],
            "properties": {
                "discount_type": { "const": DiscountType::FixedAmount },
                "discount_value": { "type": "integer", "description": "Whole cents." }
            }
        }
    ])
}

/// An amount in cents; `net + tax == gross` always holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PriceAmount {
    pub net: i64,
    pub tax: i64,
    pub gross: i64,
}

/// A price with its inputs and every value derived from them. On the sales side an unqualified
/// name is the effective value the customer pays, a `regular_` one the value before the discount.
#[derive(Clone, Debug, Serialize)]
pub struct CalculatedPrice {
    #[serde(flatten)]
    pub input: PriceInput,
    pub purchase_price: PriceAmount,
    pub purchase_cost: PriceAmount,
    pub calculated_purchase_cost_percent: Decimal,
    pub purchase_total: PriceAmount,
    pub regular_sales_margin: PriceAmount,
    pub calculated_regular_sales_margin_percent: Decimal,
    pub regular_sales_total: PriceAmount,
    pub sales_discount: PriceAmount,
    pub sales_margin: PriceAmount,
    pub calculated_sales_margin_percent: Decimal,
    pub sales_total: PriceAmount,
    /// The rate the sales side was taxed with, which an order keeps for its invoice.
    #[serde(skip)]
    pub sales_vat_percent: i32,
}

/// Calculates a validated input without storing it, and enforces the rules that depend on the VAT
/// rates and the active rows.
pub async fn prepare(input: PriceInput) -> laravel::Result<CalculatedPrice> {
    let input = input.without_inactive_inputs();

    match (input.discount_type, &input.discount_value) {
        (Some(DiscountType::Percentage), Some(value)) if *value > Decimal::from(100) => {
            invalid!(discount_value => "A percentage discount must be at most 100.");
        }
        (Some(DiscountType::FixedAmount), Some(value)) if !value.is_integer() => {
            invalid!(discount_value => "A fixed discount must be whole cents.");
        }
        _ => {}
    }

    let purchase_vat = Vat::find_or_fail(input.purchase_vat_id).await?;
    let sales_vat = Vat::find_or_fail(input.sales_vat_id).await?;
    let price = calculate(input, purchase_vat.percent, sales_vat.percent);

    let mut errors = InvalidInput::new();
    let regular = price.regular_sales_total;
    if regular.net < 0 || regular.gross < 0 {
        errors.add(price.input.sales_input_field(), "The sales total must not be negative.");
    } else if price.input.discount_type == Some(DiscountType::FixedAmount)
        && discount_cents(&price.input) > regular.gross
    {
        errors.add("discount_value", "The discount must not exceed the sales total.");
    } else if price.input.discount_type.is_some() && price.sales_discount.gross == 0 {
        errors.add("discount_value", "The discount must reduce the sales total.");
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(price)
}

/// An all-zero price on the default VAT rate, or on the oldest one when none is the default.
pub async fn default_price() -> laravel::Result<Option<CalculatedPrice>> {
    let vat = Vat::query()
        .order_by(Vat::is_default.desc())
        .order_by(Vat::id)
        .first()
        .await?;

    Ok(vat.map(|vat| calculate(PriceInput::zero(vat.id), vat.percent, vat.percent)))
}

/// Writes a supplier's net purchase price into the price `price_id`, or into a new all-zero price on
/// the default VAT rate. A sales side that is not a fixed total keeps its regular total by becoming
/// the margin that reaches it. Answers the price id and whether the row changed, or `None` when no
/// VAT rate exists to create a price on.
pub async fn sync_purchase_price(
    price_id: Option<i64>,
    purchase_net_cents: i32,
) -> laravel::Result<Option<(i64, bool)>> {
    let Some(price_id) = price_id else {
        let Some(vat) = Vat::query()
            .order_by(Vat::is_default.desc())
            .order_by(Vat::id)
            .first()
            .await?
        else {
            return Ok(None);
        };
        let input = PriceInput {
            purchase_price_input_cents: purchase_net_cents,
            ..PriceInput::zero(vat.id)
        };
        return Ok(Some((create!(Price { ..&input }).await?.id, true)));
    };

    let mut stored = Price::query()
        .filter(Price::id.eq(price_id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("the price row {price_id} disappeared")))?;
    let purchase_vat = Vat::find_or_fail(stored.purchase_vat_id).await?;
    let sales_vat = Vat::find_or_fail(stored.sales_vat_id).await?;
    let current = PriceInput::from(stored.clone());
    let input = with_purchase_price(
        current.clone(),
        purchase_net_cents,
        purchase_vat.percent,
        sales_vat.percent,
    );
    if input == current {
        return Ok(Some((price_id, false)));
    }
    update!(stored { ..&input }).await?;

    Ok(Some((price_id, true)))
}

fn with_purchase_price(
    stored: PriceInput,
    purchase_net_cents: i32,
    purchase_vat_percent: i32,
    sales_vat_percent: i32,
) -> PriceInput {
    let purchase_price_input_cents = match stored.purchase_calculation_mode {
        CalculationMode::Net => purchase_net_cents,
        CalculationMode::Gross => {
            let amount = PriceAmount::from_input(
                purchase_net_cents.into(),
                CalculationMode::Net,
                purchase_vat_percent.into(),
            );
            amount.gross as i32
        }
    };
    let input = PriceInput {
        purchase_price_input_cents,
        ..stored.clone()
    };
    if stored.sales_active_row == SalesActiveRow::Total {
        return input;
    }
    let mode = stored.sales_calculation_mode;
    let regular_total = calculate(stored, purchase_vat_percent, sales_vat_percent).regular_sales_total;
    let purchase_total = calculate(input.clone(), purchase_vat_percent, sales_vat_percent).purchase_total;

    PriceInput {
        sales_active_row: SalesActiveRow::Margin,
        sales_margin_input_cents: (regular_total.in_mode(mode) - purchase_total.in_mode(mode)) as i32,
        sales_margin_percent: Decimal::from(0),
        ..input
    }
}

/// The stored prices among `ids`, calculated with the current VAT rates, keyed by price id.
pub async fn find(ids: &[i64]) -> laravel::Result<HashMap<i64, CalculatedPrice>> {
    let prices = Price::query()
        .filter(Price::id.is_in(ids))
        .with((Price::purchase_vat, Price::sales_vat))
        .get()
        .await?;

    Ok(prices
        .into_iter()
        .map(|price| {
            let (purchase_vat, sales_vat) = (price.purchase_vat.percent, price.sales_vat.percent);
            (price.id, calculate(PriceInput::from(price), purchase_vat, sales_vat))
        })
        .collect())
}

/// Purchase price, purchase cost and purchase total, then the sales side on top of the purchase
/// total, then the discount. Every cent rounds half away from zero.
pub fn calculate(input: PriceInput, purchase_vat_percent: i32, sales_vat_percent: i32) -> CalculatedPrice {
    let purchase_mode = input.purchase_calculation_mode;
    let purchase_vat_percent = i64::from(purchase_vat_percent);
    let purchase_price = PriceAmount::from_input(
        input.purchase_price_input_cents.into(),
        purchase_mode,
        purchase_vat_percent,
    );
    let cost_percent = hundredths(&input.purchase_cost_percent);
    let (purchase_cost, calculated_purchase_cost_percent) = match input.purchase_active_row {
        PurchaseActiveRow::Cost => {
            let cost = PriceAmount::from_input(
                input.purchase_cost_input_cents.into(),
                purchase_mode,
                purchase_vat_percent,
            );
            let percent = ratio(cost.in_mode(purchase_mode), purchase_price.in_mode(purchase_mode));
            (cost, percent)
        }
        PurchaseActiveRow::CostPercent => {
            let cents = percent_of(purchase_price.in_mode(purchase_mode), cost_percent);
            let cost = PriceAmount::from_input(cents, purchase_mode, purchase_vat_percent);
            (cost, cost_percent)
        }
    };
    let purchase_total = purchase_price + purchase_cost;

    let sales = Sales {
        mode: input.sales_calculation_mode,
        vat_percent: i64::from(sales_vat_percent),
        base: purchase_total.in_mode(input.sales_calculation_mode),
    };
    let regular = sales.regular(&input);
    let effective = match (input.discount_type, &input.discount_value) {
        (Some(DiscountType::Percentage), Some(value)) => {
            sales.discounted(&regular, percent_of(regular.total.gross, hundredths(value)))
        }
        (Some(DiscountType::FixedAmount), Some(_)) => {
            let saving = discount_cents(&input).min(regular.total.gross);
            sales.discounted(&regular, saving)
        }
        _ => regular,
    };

    CalculatedPrice {
        input,
        purchase_price,
        purchase_cost,
        calculated_purchase_cost_percent: percent(calculated_purchase_cost_percent),
        purchase_total,
        regular_sales_margin: regular.margin,
        calculated_regular_sales_margin_percent: percent(regular.margin_percent),
        regular_sales_total: regular.total,
        sales_discount: regular.total - effective.total,
        sales_margin: effective.margin,
        calculated_sales_margin_percent: percent(effective.margin_percent),
        sales_total: effective.total,
        sales_vat_percent,
    }
}

impl From<Price> for PriceInput {
    fn from(price: Price) -> Self {
        Self {
            purchase_vat_id: price.purchase_vat_id,
            purchase_calculation_mode: price.purchase_calculation_mode,
            purchase_active_row: price.purchase_active_row,
            purchase_price_input_cents: price.purchase_price_input_cents,
            purchase_cost_input_cents: price.purchase_cost_input_cents,
            purchase_cost_percent: price.purchase_cost_percent,
            sales_vat_id: price.sales_vat_id,
            sales_calculation_mode: price.sales_calculation_mode,
            sales_active_row: price.sales_active_row,
            sales_margin_input_cents: price.sales_margin_input_cents,
            sales_margin_percent: price.sales_margin_percent,
            sales_total_input_cents: price.sales_total_input_cents,
            discount_type: price.discount_type,
            discount_value: price.discount_value,
        }
    }
}

impl PriceInput {
    fn zero(vat_id: i64) -> Self {
        Self {
            purchase_vat_id: vat_id,
            purchase_calculation_mode: CalculationMode::Net,
            purchase_active_row: PurchaseActiveRow::Cost,
            purchase_price_input_cents: 0,
            purchase_cost_input_cents: 0,
            purchase_cost_percent: Decimal::from(0),
            sales_vat_id: vat_id,
            sales_calculation_mode: CalculationMode::Gross,
            sales_active_row: SalesActiveRow::Total,
            sales_margin_input_cents: 0,
            sales_margin_percent: Decimal::from(0),
            sales_total_input_cents: 0,
            discount_type: None,
            discount_value: None,
        }
    }

    // The same price always stores the same row, whatever the inactive inputs held...
    fn without_inactive_inputs(mut self) -> Self {
        if self.purchase_active_row != PurchaseActiveRow::Cost {
            self.purchase_cost_input_cents = 0;
        }
        if self.purchase_active_row != PurchaseActiveRow::CostPercent {
            self.purchase_cost_percent = Decimal::from(0);
        }
        if self.sales_active_row != SalesActiveRow::Margin {
            self.sales_margin_input_cents = 0;
        }
        if self.sales_active_row != SalesActiveRow::MarginPercent {
            self.sales_margin_percent = Decimal::from(0);
        }
        if self.sales_active_row != SalesActiveRow::Total {
            self.sales_total_input_cents = 0;
        }
        self
    }

    fn sales_input_field(&self) -> &'static str {
        match self.sales_active_row {
            SalesActiveRow::Margin => "sales_margin_input_cents",
            SalesActiveRow::MarginPercent => "sales_margin_percent",
            SalesActiveRow::Total => "sales_total_input_cents",
        }
    }
}

struct Sales {
    mode: CalculationMode,
    vat_percent: i64,
    base: i64,
}

#[derive(Clone, Copy)]
struct SalesSide {
    margin: PriceAmount,
    total: PriceAmount,
    margin_percent: i64,
}

impl Sales {
    fn regular(&self, input: &PriceInput) -> SalesSide {
        match input.sales_active_row {
            SalesActiveRow::Margin => {
                let margin = self.amount(input.sales_margin_input_cents.into());
                SalesSide {
                    margin,
                    total: self.amount(self.base + margin.in_mode(self.mode)),
                    margin_percent: ratio(margin.in_mode(self.mode), self.base),
                }
            }
            SalesActiveRow::MarginPercent => {
                let margin_percent = hundredths(&input.sales_margin_percent);
                let margin_cents = percent_of(self.base, margin_percent);
                SalesSide {
                    margin: self.amount(margin_cents),
                    total: self.amount(self.base + margin_cents),
                    margin_percent,
                }
            }
            SalesActiveRow::Total => self.with_total(self.amount(input.sales_total_input_cents.into())),
        }
    }

    fn discounted(&self, regular: &SalesSide, saving: i64) -> SalesSide {
        let gross = regular.total.gross - saving;

        self.with_total(PriceAmount::from_input(gross, CalculationMode::Gross, self.vat_percent))
    }

    fn with_total(&self, total: PriceAmount) -> SalesSide {
        let margin_cents = total.in_mode(self.mode) - self.base;

        SalesSide {
            margin: self.amount(margin_cents),
            total,
            margin_percent: ratio(margin_cents, self.base),
        }
    }

    fn amount(&self, cents: i64) -> PriceAmount {
        PriceAmount::from_input(cents, self.mode, self.vat_percent)
    }
}

impl PriceAmount {
    fn from_input(cents: i64, mode: CalculationMode, vat_percent: i64) -> Self {
        match mode {
            CalculationMode::Net => {
                let tax = percent_of(cents, vat_percent * 100);
                Self {
                    net: cents,
                    tax,
                    gross: cents + tax,
                }
            }
            CalculationMode::Gross => {
                let net = divide_rounded(cents * 100, 100 + vat_percent);
                Self {
                    net,
                    tax: cents - net,
                    gross: cents,
                }
            }
        }
    }

    fn in_mode(&self, mode: CalculationMode) -> i64 {
        match mode {
            CalculationMode::Net => self.net,
            CalculationMode::Gross => self.gross,
        }
    }
}

impl Add for PriceAmount {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            net: self.net + other.net,
            tax: self.tax + other.tax,
            gross: self.gross + other.gross,
        }
    }
}

impl Sub for PriceAmount {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self {
            net: self.net - other.net,
            tax: self.tax - other.tax,
            gross: self.gross - other.gross,
        }
    }
}

fn discount_cents(input: &PriceInput) -> i64 {
    input.discount_value.as_ref().and_then(Decimal::to_i64).unwrap_or(0)
}

/// `percent` hundredths of a percent of `cents`.
pub(crate) fn percent_of(cents: i64, percent: i64) -> i64 {
    divide_rounded(cents * percent, 10_000)
}

/// `amount` as hundredths of a percent of `base`; zero for a zero base.
fn ratio(amount: i64, base: i64) -> i64 {
    if base == 0 {
        0
    } else {
        divide_rounded(amount * 10_000, base)
    }
}

pub(crate) fn divide_rounded(numerator: i64, denominator: i64) -> i64 {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;

    if 2 * remainder.abs() >= denominator.abs() {
        quotient + numerator.signum() * denominator.signum()
    } else {
        quotient
    }
}

// Validation limits percentages to two decimals, so the scaled value is exact...
pub(crate) fn hundredths(percent: &Decimal) -> i64 {
    (percent * &Decimal::from(100)).to_i64().unwrap_or(0)
}

fn percent(hundredths: i64) -> Decimal {
    (Decimal::from(hundredths) / Decimal::from(100)).with_scale(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> PriceInput {
        PriceInput::zero(1)
    }

    fn calculate_19(input: PriceInput) -> CalculatedPrice {
        calculate(input, 19, 19)
    }

    fn amount(net: i64, tax: i64, gross: i64) -> PriceAmount {
        PriceAmount { net, tax, gross }
    }

    #[test]
    fn rounds_half_away_from_zero() {
        assert_eq!(divide_rounded(5, 2), 3);
        assert_eq!(divide_rounded(-5, 2), -3);
        assert_eq!(divide_rounded(7, 3), 2);
        assert_eq!(divide_rounded(-7, 2), -4);
        assert_eq!(divide_rounded(5, -2), -3);
    }

    #[test]
    fn a_net_purchase_price_adds_its_vat() {
        let price = calculate_19(PriceInput {
            purchase_price_input_cents: 1000,
            purchase_cost_input_cents: 250,
            ..input()
        });

        assert_eq!(price.purchase_price, amount(1000, 190, 1190));
        assert_eq!(price.purchase_cost, amount(250, 48, 298));
        assert_eq!(price.calculated_purchase_cost_percent, percent(2500));
        assert_eq!(price.purchase_total, amount(1250, 238, 1488));
    }

    #[test]
    fn a_gross_input_takes_its_vat_out() {
        let price = calculate_19(PriceInput {
            purchase_calculation_mode: CalculationMode::Gross,
            purchase_price_input_cents: 1190,
            purchase_active_row: PurchaseActiveRow::CostPercent,
            purchase_cost_percent: "12.5".parse().unwrap(),
            ..input()
        });

        assert_eq!(price.purchase_price, amount(1000, 190, 1190));
        assert_eq!(price.purchase_cost, amount(125, 24, 149));
        assert_eq!(price.purchase_total, amount(1125, 214, 1339));
    }

    #[test]
    fn the_sales_total_leaves_the_margin_above_the_purchase_total() {
        let price = calculate_19(PriceInput {
            purchase_price_input_cents: 1000,
            sales_total_input_cents: 2380,
            ..input()
        });

        assert_eq!(price.regular_sales_total, amount(2000, 380, 2380));
        assert_eq!(price.regular_sales_margin, amount(1000, 190, 1190));
        assert_eq!(price.calculated_regular_sales_margin_percent, percent(10_000));
        assert_eq!(price.sales_total, price.regular_sales_total);
        assert_eq!(price.sales_discount, PriceAmount::default());
    }

    #[test]
    fn a_margin_is_added_to_the_purchase_total() {
        let price = calculate_19(PriceInput {
            purchase_price_input_cents: 1000,
            sales_calculation_mode: CalculationMode::Net,
            sales_active_row: SalesActiveRow::Margin,
            sales_margin_input_cents: 333,
            ..input()
        });

        assert_eq!(price.regular_sales_margin, amount(333, 63, 396));
        assert_eq!(price.regular_sales_total, amount(1333, 253, 1586));
        assert_eq!(price.calculated_regular_sales_margin_percent, percent(3330));
    }

    #[test]
    fn a_margin_percent_may_be_negative() {
        let price = calculate_19(PriceInput {
            purchase_price_input_cents: 1000,
            sales_calculation_mode: CalculationMode::Net,
            sales_active_row: SalesActiveRow::MarginPercent,
            sales_margin_percent: "-10.25".parse().unwrap(),
            ..input()
        });

        assert_eq!(price.regular_sales_margin, amount(-103, -20, -123));
        assert_eq!(price.regular_sales_total, amount(897, 170, 1067));
        assert_eq!(price.calculated_regular_sales_margin_percent, percent(-1025));
    }

    #[test]
    fn a_percentage_discount_reduces_the_regular_gross() {
        let price = calculate_19(PriceInput {
            purchase_price_input_cents: 1000,
            sales_total_input_cents: 2380,
            discount_type: Some(DiscountType::Percentage),
            discount_value: Some("10".parse().unwrap()),
            ..input()
        });

        assert_eq!(price.sales_total, amount(1800, 342, 2142));
        assert_eq!(price.sales_discount, amount(200, 38, 238));
        assert_eq!(price.sales_margin, amount(800, 152, 952));
        assert_eq!(price.calculated_sales_margin_percent, percent(8000));
        assert_eq!(price.regular_sales_total, amount(2000, 380, 2380));
    }

    #[test]
    fn a_fixed_discount_never_saves_more_than_the_price() {
        let price = calculate_19(PriceInput {
            sales_total_input_cents: 500,
            discount_type: Some(DiscountType::FixedAmount),
            discount_value: Some("900".parse().unwrap()),
            ..input()
        });

        assert_eq!(price.sales_total, PriceAmount::default());
        assert_eq!(price.sales_discount.gross, 500);
    }

    #[test]
    fn a_zero_purchase_total_has_no_margin_percent() {
        let price = calculate_19(PriceInput {
            sales_total_input_cents: 119,
            ..input()
        });

        assert_eq!(price.calculated_regular_sales_margin_percent, percent(0));
    }

    #[test]
    fn each_side_uses_its_own_vat() {
        let price = calculate(
            PriceInput {
                purchase_price_input_cents: 1000,
                sales_total_input_cents: 1070,
                ..input()
            },
            19,
            7,
        );

        assert_eq!(price.purchase_total, amount(1000, 190, 1190));
        assert_eq!(price.regular_sales_total, amount(1000, 70, 1070));
        assert_eq!(price.regular_sales_margin, amount(-112, -8, -120));
    }

    #[test]
    fn inactive_inputs_are_stored_as_zero() {
        let input = PriceInput {
            purchase_cost_input_cents: 300,
            purchase_cost_percent: "5".parse().unwrap(),
            sales_active_row: SalesActiveRow::Margin,
            sales_margin_input_cents: 100,
            sales_margin_percent: "8".parse().unwrap(),
            sales_total_input_cents: 999,
            ..input()
        }
        .without_inactive_inputs();

        assert_eq!(input.purchase_cost_input_cents, 300);
        assert_eq!(input.purchase_cost_percent, Decimal::from(0));
        assert_eq!(input.sales_margin_input_cents, 100);
        assert_eq!(input.sales_margin_percent, Decimal::from(0));
        assert_eq!(input.sales_total_input_cents, 0);
    }
}
