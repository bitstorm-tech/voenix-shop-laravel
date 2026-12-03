use laravel::numeric::Decimal;
use serde::Serialize;

use crate::models::{Cart, CartItem, CartOwner, Country, DiscountType, Promotion};
use crate::support::catalog::{self, ArticleType};
use crate::support::pricing::{hundredths, percent_of};

/// The cart as the customer sees it, recalculated on every read. A cart has no shipping country
/// yet, so the totals cover the merchandise only; the checkout adds shipping.
#[derive(Serialize, Default)]
pub struct CartView {
    /// `None` while the visitor has no cart yet.
    pub id: Option<i64>,
    pub items: Vec<CartLine>,
    pub subtotal: i64,
    pub discount_amount: i64,
    pub total: i64,
    pub total_items: i64,
    pub applied_promotion: Option<AppliedPromotion>,
}

/// One line: the prices are the snapshots taken when it was added; names, colours and
/// availability are current master data.
#[derive(Serialize)]
pub struct CartLine {
    pub id: i64,
    pub article_type: ArticleType,
    pub article_id: i64,
    pub variant_id: i64,
    pub article_name: String,
    pub variant_name: String,
    pub outside_color_code: Option<String>,
    pub inside_color_code: Option<String>,
    pub available: bool,
    pub price: i64,
    pub quantity: i32,
    pub image_id: i64,
    pub prompt_id: Option<i64>,
    pub prompt_price: i64,
}

#[derive(Serialize)]
pub struct AppliedPromotion {
    pub id: i64,
    pub name: String,
    pub promotion_code: String,
    pub discount_type: DiscountType,
    pub discount_value: Decimal,
}

/// The amounts of a cart in whole cents; `total = subtotal + shipping - discount`.
#[derive(Debug, PartialEq, Eq)]
pub struct CartTotals {
    pub subtotal: i64,
    pub shipping: i64,
    pub discount: i64,
    pub total: i64,
}

/// The owner's active cart, or the empty view when there is none.
pub async fn view(owner: &CartOwner) -> laravel::Result<CartView> {
    let Some(cart) = Cart::active(owner).await? else {
        return Ok(CartView::default());
    };
    let items = cart.cart_items().order_by(CartItem::position).get().await?;
    let promotion = match cart.promotion_id {
        Some(id) => Promotion::find(id).await?,
        None => None,
    };
    let variants = catalog::find(&items.iter().map(CartItem::variant).collect::<Vec<_>>()).await?;
    let subtotal = items.iter().map(CartItem::total_cents).sum();
    let totals = totals(subtotal, discount_of_promotion(promotion.as_ref()), None);

    let lines = items
        .iter()
        .filter_map(|item| {
            let variant = variants.get(&item.variant())?;
            Some(CartLine {
                id: item.id,
                article_type: variant.article_type,
                article_id: variant.article_id,
                variant_id: item.variant().id,
                article_name: variant.article_name.clone(),
                variant_name: variant.variant_name.clone(),
                outside_color_code: variant.outside_color_code.clone(),
                inside_color_code: variant.inside_color_code.clone(),
                available: variant.is_purchasable(),
                price: item.price_cents,
                quantity: item.quantity,
                image_id: item.print_image_id,
                prompt_id: item.prompt_id,
                prompt_price: item.prompt_price_cents,
            })
        })
        .collect();

    Ok(CartView {
        id: Some(cart.id),
        items: lines,
        subtotal: totals.subtotal,
        discount_amount: totals.discount,
        total: totals.total,
        total_items: items.iter().map(|item| i64::from(item.quantity)).sum(),
        applied_promotion: promotion.map(|promotion| AppliedPromotion {
            id: promotion.id,
            name: promotion.name,
            promotion_code: promotion.coupon_code,
            discount_type: promotion.discount_type,
            discount_value: promotion.discount_value,
        }),
    })
}

/// How many units the owner's active cart holds, for the header.
pub async fn item_count(owner: &CartOwner) -> laravel::Result<i64> {
    let Some(cart) = Cart::active(owner).await? else {
        return Ok(0);
    };
    let quantity: Option<i64> = cart.cart_items().sum(CartItem::quantity).await?;

    Ok(quantity.unwrap_or(0))
}

/// What shipping to one country costs: `cost`, unless the subtotal reaches `free_from`.
#[derive(Clone, Copy, Debug)]
pub struct ShippingRate {
    pub cost: i64,
    pub free_from: Option<i64>,
}

impl From<&Country> for ShippingRate {
    fn from(country: &Country) -> Self {
        Self {
            cost: country.shipping_cost_cents.into(),
            free_from: country.free_shipping_threshold_cents.map(i64::from),
        }
    }
}

pub fn discount_of_promotion(promotion: Option<&Promotion>) -> Option<(DiscountType, &Decimal)> {
    promotion.map(|promotion| (promotion.discount_type, &promotion.discount_value))
}

/// The one formula a cart is added up by; the cart page knows no country yet and ships for free.
/// Shipping follows the subtotal before the coupon, so a coupon never takes free shipping away.
/// The discount's base is subtotal plus shipping and never exceeded: a percentage above 100 counts
/// as 100 and halves round up, so a coupon makes a cart free, never negative.
pub fn totals(subtotal: i64, discount: Option<(DiscountType, &Decimal)>, shipping: Option<ShippingRate>) -> CartTotals {
    let shipping = match shipping {
        Some(rate) if subtotal > 0 && !rate.free_from.is_some_and(|threshold| subtotal >= threshold) => rate.cost,
        _ => 0,
    };
    let base = subtotal + shipping;
    let discount = match discount {
        Some((discount_type, value)) if base > 0 => discount_of(base, discount_type, value),
        _ => 0,
    };

    CartTotals {
        subtotal,
        shipping,
        discount,
        total: base - discount,
    }
}

fn discount_of(base: i64, discount_type: DiscountType, value: &Decimal) -> i64 {
    let requested = match discount_type {
        DiscountType::Percentage => percent_of(base, hundredths(value).min(10_000)),
        DiscountType::FixedAmount => value.to_i64().unwrap_or(0),
    };

    requested.clamp(0, base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn discounted(subtotal: i64, discount_type: DiscountType, value: &str) -> CartTotals {
        totals(subtotal, Some((discount_type, &value.parse().unwrap())), None)
    }

    fn germany(cost: i64, free_from: Option<i64>) -> ShippingRate {
        ShippingRate { cost, free_from }
    }

    #[test]
    fn without_a_promotion_the_total_is_the_subtotal() {
        assert_eq!(
            totals(5980, None, None),
            CartTotals {
                subtotal: 5980,
                shipping: 0,
                discount: 0,
                total: 5980
            }
        );
    }

    #[test]
    fn a_percentage_rounds_half_up_and_counts_at_most_100() {
        assert_eq!(discounted(1005, DiscountType::Percentage, "10").discount, 101);
        assert_eq!(discounted(1005, DiscountType::Percentage, "150").total, 0);
    }

    #[test]
    fn a_fixed_amount_never_makes_a_cart_negative() {
        assert_eq!(
            discounted(1000, DiscountType::FixedAmount, "5000"),
            CartTotals {
                subtotal: 1000,
                shipping: 0,
                discount: 1000,
                total: 0
            }
        );
    }

    #[test]
    fn an_empty_cart_gets_no_discount() {
        assert_eq!(discounted(0, DiscountType::FixedAmount, "500").discount, 0);
    }

    #[test]
    fn shipping_is_free_from_the_threshold_on_and_joins_the_discount_base() {
        let country = germany(490, Some(5000));
        assert_eq!(totals(4999, None, Some(country)).shipping, 490);
        assert_eq!(totals(5000, None, Some(country)).shipping, 0);

        let discount = "10".parse().unwrap();
        assert_eq!(
            totals(1000, Some((DiscountType::Percentage, &discount)), Some(country)),
            CartTotals {
                subtotal: 1000,
                shipping: 490,
                discount: 149,
                total: 1341
            }
        );
    }

    #[test]
    fn an_empty_cart_ships_for_nothing() {
        assert_eq!(totals(0, None, Some(germany(490, None))).total, 0);
    }
}
