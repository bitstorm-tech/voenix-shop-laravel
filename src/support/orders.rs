//! Orders as their customer reads them: the history, one order, and the permanent link from the
//! confirmation mail. Unknown and foreign orders are the same "not found".

use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{CartOwner, Order, OrderItem, OrderStatus, Payment, PaymentStatus};
use crate::support::catalog::ArticleType;
use crate::support::production;
use crate::support::production::shipping::{CustomerShipment, ShippingStatus};

/// The same representation for every read. All amounts are cents and
/// `total = subtotal + shipping_cost - discount_amount`. `payment_status` is `None` for an order
/// that never had a payment, a free one.
#[derive(Serialize)]
pub struct OrderView {
    pub order_id: i64,
    pub created_at: Timestamp,
    pub status: OrderStatus,
    pub payment_status: Option<PaymentStatus>,
    /// `None` until the order is paid and its production requested.
    pub shipping_status: Option<ShippingStatus>,
    pub shipments: Vec<CustomerShipment>,
    pub subtotal: i64,
    pub shipping_cost: i64,
    pub discount_amount: i64,
    pub total: i64,
    pub items: Vec<OrderLine>,
}

/// One ordered line, priced as it was bought.
#[derive(Serialize)]
pub struct OrderLine {
    pub order_item_id: i64,
    pub article_id: i64,
    pub variant_id: i64,
    pub article_type: ArticleType,
    pub article_name: String,
    pub variant_name: String,
    pub quantity: i32,
    pub price: i64,
    pub prompt_price: i64,
    pub image_id: i64,
}

/// The owner's orders, newest first, with their stored payment status; Mollie is not asked.
// shortcut: the whole history in one answer; paginate once customers have many orders.
pub async fn history(owner: &CartOwner) -> laravel::Result<Vec<OrderView>> {
    let orders = Order::query()
        .filter(Order::readable_by(owner))
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .get()
        .await?;

    views(orders).await
}

/// One order the owner may read.
pub async fn readable(owner: &CartOwner, order_id: i64) -> laravel::Result<Option<Order>> {
    Order::first_where(Order::id.eq(order_id) & Order::readable_by(owner)).await
}

/// The order a link from the confirmation mail names; a malformed token never reaches the database.
pub async fn by_access_token(token: &str) -> laravel::Result<Option<Order>> {
    let well_formed = token.len() == 43 && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !well_formed {
        return Ok(None);
    }

    Order::first_where(Order::access_token.eq(token)).await
}

pub async fn view(order: Order) -> laravel::Result<OrderView> {
    Ok(views(vec![order]).await?.remove(0))
}

async fn views(orders: Vec<Order>) -> laravel::Result<Vec<OrderView>> {
    let ids: Vec<i64> = orders.iter().map(|order| order.id).collect();
    let mut payments = Payment::current_of(&ids).await?;
    let mut shipping = production::shipping::of_orders(&ids).await?;
    let mut items = OrderItem::query()
        .filter(OrderItem::order_id.is_in(&ids))
        .order_by(OrderItem::position)
        .get()
        .await?;

    Ok(orders
        .into_iter()
        .map(|order| {
            let (shipping_status, shipments) = shipping
                .remove(&order.id)
                .map_or((None, Vec::new()), |(status, shipments)| (Some(status), shipments));
            let lines = items
                .extract_if(.., |item| item.order_id == order.id)
                .map(|item| OrderLine {
                    order_item_id: item.id,
                    article_id: item.article_id,
                    variant_id: item.variant_id,
                    article_type: item.article_type,
                    article_name: item.article_name,
                    variant_name: item.variant_name,
                    quantity: item.quantity,
                    price: item.price_cents,
                    prompt_price: item.prompt_price_cents,
                    image_id: item.print_image_id,
                })
                .collect();
            OrderView {
                order_id: order.id,
                created_at: order.created_at,
                status: order.status,
                payment_status: payments.remove(&order.id).map(|payment| payment.status),
                shipping_status,
                shipments,
                subtotal: order.subtotal_cents,
                shipping_cost: order.shipping_cost_cents,
                discount_amount: order.discount_cents,
                total: order.total_cents,
                items: lines,
            }
        })
        .collect())
}
