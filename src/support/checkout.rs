//! The checkout: a customer's active cart becomes an order and, unless the order is free, a Mollie
//! payment. Nothing about the money comes from the client: prices, shipping, the coupon and the
//! total are read from the stored cart.
//!
//! The first transaction holds the cart lock while it reserves the coupon, places the order with
//! its confirmation mail and settles a free order. A refusal raises a validation error inside it,
//! so the rollback takes back everything, a reservation included. The payment starts in its own
//! transaction; once it stands, a second one closes the cart. When Mollie refuses, the order is
//! cancelled and the cart stays active for the next attempt.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, invalid};

use crate::mail::OrderConfirmation;
use crate::models::{
    Cart, CartItem, CartOwner, CartStatus, Country, Order, OrderAddress, OrderEvent, OrderEventKind, OrderItem,
    OrderStatus, PaidBy, Promotion,
};
use crate::support::cart::{self, ShippingRate};
use crate::support::catalog::{self, ArticleType, CatalogVariant};
use crate::support::payments::{self, Started};

/// The `integer` columns of an order hold at most this many cents.
const MAX_ORDER_CENTS: i64 = 2_147_483_647;

/// One address as the checkout form sends it. The contact sits on the shipping address only; the
/// billing address's `email` and `phone` are ignored.
#[laravel::input]
#[derive(Clone, Debug)]
pub struct CheckoutAddress {
    #[validate(required, max_length(100))]
    pub first_name: String,
    #[validate(required, max_length(100))]
    pub last_name: String,
    #[validate(required, max_length(200))]
    pub street: String,
    #[validate(required, max_length(20))]
    pub house_number: String,
    #[validate(required, max_length(10))]
    pub postal_code: String,
    #[validate(required, max_length(100))]
    pub city: String,
    #[transform(uppercase)]
    #[validate(required, regex(r"\A[A-Z]{2}\z").message("The country must be a two-letter code."))]
    pub country: String,
    #[validate(email, max_length(255))]
    pub email: Option<String>,
    #[validate(max_length(50))]
    pub phone: Option<String>,
}

/// `billing_address: null` means "same as shipping". A signed-in customer may keep either address
/// in the profile.
#[laravel::input]
pub struct CheckoutInput {
    pub shipping_address: CheckoutAddress,
    pub billing_address: Option<CheckoutAddress>,
    #[serde(default)]
    pub remember_shipping_address: bool,
    #[serde(default)]
    pub remember_billing_address: bool,
}

impl ValidatesRequest for CheckoutInput {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field("shipping_address.email", [Rule::required()]))
    }
}

impl From<&CheckoutAddress> for OrderAddress {
    fn from(address: &CheckoutAddress) -> Self {
        Self {
            first_name: address.first_name.clone(),
            last_name: address.last_name.clone(),
            street: address.street.clone(),
            house_number: address.house_number.clone(),
            postal_code: address.postal_code.clone(),
            city: address.city.clone(),
            country: address.country.clone(),
        }
    }
}

/// Where a checkout or a retried payment ends; anything else is a validation error.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Off to Mollie.
    Pay(String),
    /// Nothing is left to pay: the order is free or was paid already.
    Settled(i64),
}

/// Turns the owner's active cart into an order and, unless that order is free, a payment.
pub async fn checkout(owner: &CartOwner, input: &CheckoutInput) -> laravel::Result<Outcome> {
    let placed = db::transaction(async |_| place(owner, input).await).await?;
    let order = match placed {
        Placement::Settled(order_id) => {
            tracing::info!(order_id, "Checkout settled without payment");
            return Ok(Outcome::Settled(order_id));
        }
        Placement::Payable(order) => order,
    };
    tracing::info!(order_id = order.id, "Checkout proceeds with order");

    pay(&order, true).await
}

/// Starts the payment of an already placed order again, and closes the cart it came from once the
/// payment stands: a no-op after a normal checkout, the repair after one that died in between.
pub async fn pay(order: &Order, cancel_on_failure: bool) -> laravel::Result<Outcome> {
    match payments::start(order.id, cancel_on_failure).await? {
        Started::CheckoutUrl(url) => {
            db::transaction(async |_| close_cart(order.cart_id).await).await?;
            Ok(Outcome::Pay(url))
        }
        Started::PromotionRejected(rejection) => invalid!(checkout => rejection.code()),
        Started::NotStarted => invalid!(checkout => "PAYMENT_NOT_STARTED"),
    }
}

enum Placement {
    Payable(Box<Order>),
    Settled(i64),
}

async fn place(owner: &CartOwner, input: &CheckoutInput) -> laravel::Result<Placement> {
    let Some(cart) = Cart::lock_active(owner).await? else {
        invalid!(checkout => "CART_EMPTY");
    };
    let items = cart.cart_items().order_by(CartItem::position).get().await?;
    if items.is_empty() {
        invalid!(checkout => "CART_EMPTY");
    }
    // Only the shipping country is checked; an invoice may go anywhere...
    let shipping = &input.shipping_address;
    let Some(country) = Country::shipping_to(&shipping.country).await? else {
        invalid!("shipping_address.country" => "We do not ship to this country.");
    };
    let promotion = match cart.promotion_id {
        Some(id) => Promotion::find(id).await?,
        None => None,
    };
    let subtotal = items.iter().map(CartItem::total_cents).sum();
    let totals = cart::totals(
        subtotal,
        cart::discount_of_promotion(promotion.as_ref()),
        Some(ShippingRate::from(&country)),
    );
    if totals.subtotal + totals.shipping > MAX_ORDER_CENTS {
        invalid!(checkout => "CART_TOTAL_TOO_LARGE");
    }
    let phone = shipping.phone.clone().filter(|phone| !phone.trim().is_empty());
    // The print-on-demand partner refuses an order without a phone number...
    if phone.is_none()
        && items
            .iter()
            .any(|item| item.variant().article_type == ArticleType::Spod)
    {
        invalid!("shipping_address.phone" => "Phone is required for orders containing print-on-demand articles.");
    }
    if let Some(promotion_id) = cart.promotion_id
        && let Err(rejection) = Promotion::reserve(promotion_id, cart.id, cart.user_id).await?
    {
        invalid!(checkout => rejection.code());
    }

    // A second submission of the same cart (two tabs, a double click) is answered with its order...
    let order = match Order::live_of_cart(cart.id).await? {
        Some(order) => order,
        None => {
            let variants = catalog::find(&items.iter().map(CartItem::variant).collect::<Vec<_>>()).await?;
            let mut snapshots = Vec::with_capacity(items.len());
            for item in &items {
                match variants.get(&item.variant()).filter(|variant| variant.is_purchasable()) {
                    Some(
                        variant @ CatalogVariant {
                            sales_vat_percent: Some(vat_percent),
                            ..
                        },
                    ) => {
                        snapshots.push((item, variant, *vat_percent));
                    }
                    _ => invalid!(checkout => "CART_ITEM_UNAVAILABLE"),
                }
            }
            let order = create!(Order {
                cart_id: cart.id,
                user_id: cart.user_id,
                guest_token: cart.guest_token.clone(),
                promotion_id: cart.promotion_id,
                access_token: Order::new_access_token(),
                shipping_address: OrderAddress::from(shipping),
                billing_address: OrderAddress::from(input.billing_address.as_ref().unwrap_or(shipping)),
                email: shipping.email.clone().unwrap_or_default(),
                phone,
                subtotal_cents: totals.subtotal,
                shipping_cost_cents: totals.shipping,
                discount_cents: totals.discount,
                total_cents: totals.total,
            })
            .await?;
            let mut lines = Vec::with_capacity(snapshots.len());
            for (position, (item, variant, vat_percent)) in (1..).zip(snapshots) {
                let production = &variant.production;
                lines.push(
                    create!(OrderItem {
                        order_id: order.id,
                        position,
                        article_type: variant.article_type,
                        article_id: variant.article_id,
                        variant_id: item.variant().id,
                        article_name: &variant.article_name,
                        variant_name: &variant.variant_name,
                        supplier_article_number: production.supplier_article_number.clone(),
                        print_template_width_mm: production.print_template_width_mm,
                        print_template_height_mm: production.print_template_height_mm,
                        document_format_width_mm: production.document_format_width_mm,
                        document_format_height_mm: production.document_format_height_mm,
                        document_format_margin_bottom_mm: production.document_format_margin_bottom_mm,
                        spod_hotspot: production.spod_hotspot.clone(),
                        vat_percent,
                        quantity: item.quantity,
                        price_cents: item.price_cents,
                        prompt_price_cents: item.prompt_price_cents,
                        prompt_id: item.prompt_id,
                        print_image_id: item.print_image_id,
                    })
                    .await?,
                );
            }
            OrderEvent::record(order.id, OrderEventKind::Placed).await?;
            // Queued inside the transaction, so an order and its mail are one committed fact...
            laravel::mail::to(order.email.as_str())
                .queue(OrderConfirmation::new(&order, &lines)?)
                .await?;
            order
        }
    };

    if order.status == OrderStatus::Pending && order.total_cents > 0 {
        return Ok(Placement::Payable(Box::new(order)));
    }
    // A free order is paid right away. A live order paid while its cart stayed open (a checkout
    // that died between its transactions, paid through the retry) has nothing left to pay either...
    if order.status == OrderStatus::Pending {
        Order::mark_paid(order.id, PaidBy::FreeOrder).await?;
    }
    close_cart(cart.id).await?;

    Ok(Placement::Settled(order.id))
}

/// A cart closed by a concurrent checkout of the same cart is only worth a warning: its order is
/// placed and settled either way.
async fn close_cart(cart_id: i64) -> laravel::Result<()> {
    let closed = update!(Cart::query().filter(Cart::id.eq(cart_id) & Cart::status.eq(CartStatus::Active)) {
        status: CartStatus::CheckedOut,
    })
    .await?;
    if closed == 0 {
        tracing::warn!(cart_id, "Cart was no longer active when its checkout closed it");
    }

    Ok(())
}
