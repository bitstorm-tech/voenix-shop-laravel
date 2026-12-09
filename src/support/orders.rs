//! Orders as their customer reads them: the history, one order, and the permanent link from the
//! confirmation mail. Unknown and foreign orders are the same "not found". And orders as an admin
//! reads them: the newest ones, and everything known about one.

use laravel::db;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{
    CartOwner, OperationsFinding, Order, OrderEvent, OrderItem, OrderStatus, OutboxMail, Payment, PaymentStatus,
    ProductionJob, ProductionRequest,
};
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

/// The admin order list shows this many orders, the newest first.
const ADMIN_LIST_SIZE: u64 = 50;

/// One row of the admin order list: where the order stands and whether anything about it is stuck.
#[derive(Serialize)]
pub struct AdminOrderRow {
    pub order_id: i64,
    pub created_at: Timestamp,
    pub status: OrderStatus,
    pub payment_status: Option<PaymentStatus>,
    pub shipping_status: Option<ShippingStatus>,
    pub total: i64,
    pub email: String,
    pub open_findings: u64,
}

/// Everything known about one order: the order with its lines and every payment attempt, its
/// production, its history, its mails, and its open findings.
#[derive(Serialize)]
pub struct Timeline {
    pub order: Order,
    pub payment_status: Option<PaymentStatus>,
    /// `None` until the order is paid.
    pub production_request: Option<ProductionRequest>,
    pub production_jobs: Vec<ProductionJob>,
    pub events: Vec<OrderEvent>,
    pub mails: Vec<OutboxMail>,
    pub findings: Vec<OperationsFinding>,
}

/// The newest orders; with `email` only those placed with exactly that address, in any case, and
/// with `order_id` only that one. The payment status is the stored one; Mollie is not asked.
pub async fn admin_list(email: Option<&str>, order_id: Option<i64>) -> laravel::Result<Vec<AdminOrderRow>> {
    let mut query = Order::query();
    if let Some(email) = email {
        query = query.filter(db::raw!("lower(email) = lower({email})"));
    }
    if let Some(order_id) = order_id {
        query = query.filter(Order::id.eq(order_id));
    }
    let orders = query
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .limit(ADMIN_LIST_SIZE)
        .get()
        .await?;
    let ids: Vec<i64> = orders.iter().map(|order| order.id).collect();
    let mut payments = Payment::current_of(&ids).await?;
    let mut shipping = production::shipping::of_orders(&ids).await?;
    let findings = OperationsFinding::open_counts(&ids).await?;

    Ok(orders
        .into_iter()
        .map(|order| AdminOrderRow {
            order_id: order.id,
            created_at: order.created_at,
            status: order.status,
            payment_status: payments.remove(&order.id).map(|payment| payment.status),
            shipping_status: shipping.remove(&order.id).map(|(status, _)| status),
            total: order.total_cents,
            email: order.email,
            open_findings: findings.get(&order.id).copied().unwrap_or(0),
        })
        .collect())
}

pub async fn timeline(order_id: i64) -> laravel::Result<Timeline> {
    let order = Order::query()
        .with((Order::order_items, Order::payments))
        .filter(Order::id.eq(order_id))
        .first_or_fail()
        .await?;
    let payment_status = Payment::current_of(&[order_id])
        .await?
        .remove(&order_id)
        .map(|payment| payment.status);
    let production_jobs = ProductionJob::query()
        .with((
            ProductionJob::production_deliveries,
            ProductionJob::production_spod_order,
        ))
        .filter(ProductionJob::order_id.eq(order_id))
        .order_by(ProductionJob::id)
        .get()
        .await?;

    Ok(Timeline {
        order,
        payment_status,
        production_request: ProductionRequest::first_where(ProductionRequest::order_id.eq(order_id)).await?,
        production_jobs,
        events: OrderEvent::query()
            .filter(OrderEvent::order_id.eq(order_id))
            .order_by(OrderEvent::id)
            .get()
            .await?,
        mails: OutboxMail::of_order(order_id).await?,
        findings: OperationsFinding::open_of_order(order_id).await?,
    })
}
