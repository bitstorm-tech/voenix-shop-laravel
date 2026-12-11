use app::models::{
    ActorType, Cart, CartStatus, MailKind, Order, OrderEvent, OrderStatus, PaidBy, Payment, PaymentStatus,
    ProductionRequest, Promotion, PromotionRedemption, PromotionReservation, User,
};
use app::testing::outbox;
use laravel::db;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

const MOLLIE: &str = "api.mollie.com/v2/payments/tr_open";

fn app_with_mollie() -> Application {
    app::testing::configure()
        .with_env("MOLLIE_API_KEY", "test_key")
        .with_env("MOLLIE_WEBHOOK_SECRET", "a-webhook-secret-of-some-length")
        .create()
}

/// A pending order with a coupon its cart holds, and its open payment at Mollie.
async fn pending_order_with_coupon() -> laravel::Result<Order> {
    let promotion = create!(Promotion::factory() { usage_limit_total: 1 }).await?;
    let cart = create!(Cart::factory() { status: CartStatus::CheckedOut }).await?;
    let order = create!(Order::factory() { cart: &cart, promotion_id: promotion.id }).await?;
    Promotion::reserve(promotion.id, cart.id, None)
        .await?
        .expect("the coupon is free");
    create!(Payment::factory() { order: &order, mollie_payment_id: "tr_open" }).await?;

    Ok(order)
}

async fn change(
    app: &Application,
    admin: &User,
    order: &Order,
    body: serde_json::Value,
) -> laravel::testing::TestResponse {
    let timeline = format!("/admin/orders/{}", order.id);
    app.post(format!("{timeline}/status"))
        .acting_as(admin)
        .from(&timeline)
        .json(body)
        .await
}

/// The change, then the timeline it sends the admin back to.
async fn changed(
    app: &Application,
    admin: &User,
    order: &Order,
    body: serde_json::Value,
) -> laravel::testing::TestResponse {
    let timeline = format!("/admin/orders/{}", order.id);
    app.post(format!("{timeline}/status"))
        .acting_as(admin)
        .from(&timeline)
        .json(body)
        .follow_redirects()
        .await
}

async fn last_event(order: &Order) -> laravel::Result<OrderEvent> {
    Ok(OrderEvent::query()
        .filter(OrderEvent::order_id.eq(order.id))
        .order_by(OrderEvent::id.desc())
        .first()
        .await?
        .expect("an event"))
}

#[laravel::test(app = app_with_mollie)]
async fn marking_a_pending_order_paid_runs_the_payment_steps_and_cancels_the_open_payment(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let order = pending_order_with_coupon().await?;
    let http = client::fake().prevent_stray_requests().with(MOLLIE, 204);

    changed(
        &app,
        &admin,
        &order,
        json!({ "status": "PAID", "note": "  Bank transfer received  " }),
    )
    .await
    .assert_inertia()
    .flash("status_change", json!({ "status": "PAID", "payment_cancelled": true }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    assert_eq!(PromotionRedemption::query().count().await?, 1);
    assert!(
        ProductionRequest::first_where(ProductionRequest::order_id.eq(order.id))
            .await?
            .is_some()
    );
    assert_eq!(outbox(MailKind::OrderConfirmation).await?.len(), 1);
    let paid = last_event(&order).await?;
    assert_eq!(
        (
            paid.kind.as_str(),
            paid.actor_type,
            paid.actor_id,
            paid.cause.as_deref(),
            paid.note.as_deref()
        ),
        (
            "ORDER_PAID",
            ActorType::Admin,
            Some(admin.id),
            Some("MANUAL"),
            Some("Bank transfer received")
        )
    );
    http.assert_sent(|request| request.method() == "DELETE" && request.url().contains(MOLLIE));

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn cancelling_a_pending_order_frees_its_cart_and_warns_when_mollie_keeps_the_payment(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let order = pending_order_with_coupon().await?;
    let _http = client::fake().prevent_stray_requests().with(MOLLIE, 500);

    changed(
        &app,
        &admin,
        &order,
        json!({ "status": "CANCELLED", "note": "Customer withdrew" }),
    )
    .await
    .assert_inertia()
    .flash(
        "status_change",
        json!({ "status": "CANCELLED", "payment_cancelled": false }),
    );

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Cancelled);
    assert_eq!(PromotionReservation::query().count().await?, 0);
    assert!(Order::live_of_cart(order.cart_id).await?.is_none());
    let cancelled = last_event(&order).await?;
    assert_eq!(
        (
            cancelled.kind.as_str(),
            cancelled.cause.as_deref(),
            cancelled.note.as_deref()
        ),
        ("ORDER_CANCELLED", Some("MANUAL"), Some("Customer withdrew"))
    );

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn cancelling_a_paid_order_stops_its_production_and_keeps_the_money(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let order = pending_order_with_coupon().await?;
    Payment::move_status(Payment::query().first().await?.unwrap().id, PaymentStatus::Paid).await?;
    db::transaction(async |_| Order::mark_paid(order.id, PaidBy::FreeOrder).await).await?;
    let http = client::fake().prevent_stray_requests();

    changed(
        &app,
        &admin,
        &order,
        json!({ "status": "CANCELLED", "note": "Cannot be produced" }),
    )
    .await
    .assert_inertia()
    .flash(
        "status_change",
        json!({ "status": "CANCELLED", "payment_cancelled": null }),
    )
    .satisfies("timeline.production_request.cancelled_at", |at: Option<String>| {
        at.is_some()
    })
    .equals("timeline.events.1.kind", "ORDER_CANCELLED")
    .equals("timeline.events.1.note", "Cannot be produced");

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Cancelled);
    let request = ProductionRequest::first_where(ProductionRequest::order_id.eq(order.id))
        .await?
        .unwrap();
    assert!(request.cancelled_at.is_some());
    assert_eq!(PromotionRedemption::query().count().await?, 1);
    assert_eq!(Payment::query().first().await?.unwrap().status, PaymentStatus::Paid);
    http.assert_sent_count(0);

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn only_the_three_moves_are_allowed_and_each_needs_a_reason(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let paid = create!(Order::factory() { status: OrderStatus::Paid }).await?;
    let cancelled = create!(Order::factory() { status: OrderStatus::Cancelled }).await?;
    let pending = Order::factory().create().await?;
    let _http = client::fake().prevent_stray_requests();

    for (order, status) in [(&paid, "PAID"), (&cancelled, "PAID"), (&cancelled, "CANCELLED")] {
        change(&app, &admin, order, json!({ "status": status, "note": "Because" }))
            .await
            .assert_invalid(&["status"]);
    }
    change(
        &app,
        &admin,
        &pending,
        json!({ "status": "PENDING", "note": "Because" }),
    )
    .await
    .assert_invalid(&["status"]);
    for note in [json!("   "), json!("x".repeat(1001)), json!(null)] {
        change(&app, &admin, &pending, json!({ "status": "CANCELLED", "note": note }))
            .await
            .assert_invalid(&["note"]);
    }
    let customer = User::factory().create().await?;
    change(
        &app,
        &customer,
        &pending,
        json!({ "status": "CANCELLED", "note": "Because" }),
    )
    .await
    .assert_forbidden();

    assert_eq!(Order::find_or_fail(pending.id).await?.status, OrderStatus::Pending);
    assert_eq!(OrderEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_late_payment_after_marking_paid_changes_nothing_but_the_payment(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let order = pending_order_with_coupon().await?;
    let _http = client::fake()
        .prevent_stray_requests()
        .with(MOLLIE, |request: &client::Request| match request.method().as_str() {
            "DELETE" => client::response().status(422),
            _ => client::response().json(json!({
                "id": "tr_open",
                "status": "paid",
                "amount": { "currency": "EUR", "value": "24.80" },
            })),
        });

    changed(
        &app,
        &admin,
        &order,
        json!({ "status": "PAID", "note": "Paid in the shop" }),
    )
    .await
    .assert_inertia()
    .flash("status_change", json!({ "status": "PAID", "payment_cancelled": false }));
    app.post("/api/payments/webhook/a-webhook-secret-of-some-length")
        .form([("id", "tr_open")])
        .await
        .assert_ok();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    assert_eq!(Payment::query().first().await?.unwrap().status, PaymentStatus::Paid);
    assert_eq!(outbox(MailKind::OrderConfirmation).await?.len(), 1);
    assert_eq!(PromotionRedemption::query().count().await?, 1);

    Ok(())
}
