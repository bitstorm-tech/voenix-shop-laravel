use app::models::{
    Cart, CartStatus, MailKind, Order, OrderEvent, OrderStatus, Payment, PaymentStatus, Promotion, PromotionRedemption,
    PromotionReservation,
};
use app::support::payments;
use app::testing::{outbox, outbox_html};
use laravel::http::client;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

const SECRET: &str = "a-webhook-secret-of-some-length";

fn app_with_mollie() -> Application {
    app::testing::configure()
        .with_env("MOLLIE_API_KEY", "test_key")
        .with_env("MOLLIE_WEBHOOK_SECRET", SECRET)
        .create()
}

fn reported(id: &str, status: &str, value: &str) -> Value {
    json!({
        "id": id,
        "status": status,
        "amount": { "currency": "EUR", "value": value },
        "_links": { "checkout": { "href": format!("https://www.mollie.com/checkout/{id}") } },
    })
}

async fn webhook(app: &Application, id: &str) -> laravel::testing::TestResponse {
    app.post(format!("/api/payments/webhook/{SECRET}"))
        .form([("id", id)])
        .await
}

/// A pending order with a coupon its cart holds, and its open payment at Mollie.
async fn order_paying_with_coupon() -> laravel::Result<(Order, Payment)> {
    let promotion = create!(Promotion::factory() { usage_limit_total: 1 }).await?;
    let cart = create!(Cart::factory() { status: CartStatus::CheckedOut }).await?;
    let order = create!(Order::factory() { cart: &cart, promotion_id: promotion.id }).await?;
    Promotion::reserve(promotion.id, cart.id, None)
        .await?
        .expect("the coupon is free");
    let payment = create!(Payment::factory() { order: &order, mollie_payment_id: "tr_paying" }).await?;

    Ok((order, payment))
}

async fn kinds() -> laravel::Result<Vec<String>> {
    OrderEvent::query()
        .order_by(OrderEvent::id)
        .pluck(OrderEvent::kind)
        .await
}

#[laravel::test(app = app_with_mollie)]
async fn a_paid_report_pays_the_order_and_redeems_its_coupon(app: Application) -> laravel::Result<()> {
    let (order, payment) = order_paying_with_coupon().await?;
    let _mail = mail::fake();
    let _http = client::fake().prevent_stray_requests().with(
        "api.mollie.com/v2/payments/tr_paying",
        reported("tr_paying", "paid", "24.80"),
    );

    webhook(&app, "tr_paying").await.assert_ok();
    webhook(&app, "tr_paying").await.assert_ok();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Paid);
    assert_eq!(PromotionRedemption::query().count().await?, 1);
    assert_eq!(PromotionReservation::query().count().await?, 0);
    assert_eq!(kinds().await?, ["ORDER_PAID", "PAYMENT_STATUS_CHANGED"]);
    let confirmations = outbox(MailKind::OrderConfirmation).await?;
    assert_eq!(confirmations.len(), 1);
    assert_eq!(
        (confirmations[0].recipients.as_str(), confirmations[0].order_id),
        (order.email.as_str(), Some(order.id))
    );
    assert_eq!(
        confirmations[0]
            .content
            .as_ref()
            .map(|content| content.subject.as_str()),
        Some(format!("Bestellbestätigung #{}", order.id).as_str())
    );
    assert!(outbox_html(&confirmations[0]).contains(&format!("/order/{}", order.access_token)));

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_paid_report_with_another_amount_needs_a_human(app: Application) -> laravel::Result<()> {
    let (order, payment) = order_paying_with_coupon().await?;
    let _mail = mail::fake();
    let _http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/*", reported("tr_paying", "paid", "1.00"));

    webhook(&app, "tr_paying").await.assert_ok();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Paid);
    assert_eq!(PromotionRedemption::query().count().await?, 0);
    assert!(outbox(MailKind::OrderConfirmation).await?.is_empty());

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn an_expired_payment_gives_the_coupon_back(app: Application) -> laravel::Result<()> {
    let (order, payment) = order_paying_with_coupon().await?;
    let _http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/*", reported("tr_paying", "expired", "24.80"));

    webhook(&app, "tr_paying").await.assert_ok();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Expired);
    assert_eq!(PromotionReservation::query().count().await?, 0);
    let changed = OrderEvent::query().first().await?.and_then(|event| event.details);
    assert_eq!(
        changed,
        Some(json!({ "payment_id": payment.id, "from": "OPEN", "to": "EXPIRED" }))
    );

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn the_webhook_trusts_only_mollie(app: Application) -> laravel::Result<()> {
    order_paying_with_coupon().await?;
    let http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/*", client::response().status(500));

    app.post("/api/payments/webhook/a-guessed-secret-of-length")
        .form([("id", "tr_paying")])
        .await
        .assert_forbidden();
    app.post(format!("/api/payments/webhook/{SECRET}"))
        .form([("id", "")])
        .await
        .assert_status(400);
    webhook(&app, "tr_unknown").await.assert_ok();
    webhook(&app, "tr_paying").await.assert_status(502);

    http.assert_sent_count(1);
    assert!(kinds().await?.is_empty());

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn the_reconciliation_repairs_a_lost_webhook(app: Application) -> laravel::Result<()> {
    let (order, _) = order_paying_with_coupon().await?;
    let _http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/*", reported("tr_paying", "paid", "24.80"));

    payments::reconcile().await?;
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    app.travel(16.minutes());
    payments::reconcile().await?;
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_customer_pays_again_after_the_payment_expired(app: Application) -> laravel::Result<()> {
    let (order, payment) = order_paying_with_coupon().await?;
    let guest_token = order.guest_token.clone().unwrap_or_default();
    let http = client::fake()
        .prevent_stray_requests()
        .with(
            "api.mollie.com/v2/payments/tr_paying",
            reported("tr_paying", "expired", "24.80"),
        )
        .with("api.mollie.com/v2/payments", reported("tr_second", "open", "24.80"));
    webhook(&app, "tr_paying").await.assert_ok();

    app.post(format!("/orders/{}/payment", order.id))
        .cookie("voenix_guest", &guest_token)
        .await
        .assert_redirect_to("https://www.mollie.com/checkout/tr_second");

    let live = Payment::live_of(order.id).await?.expect("a new payment is live");
    assert_ne!(live.id, payment.id);
    assert_eq!(PromotionReservation::query().count().await?, 1);
    http.assert_sent_count(2);
    app.post(format!("/orders/{}/payment", order.id))
        .await
        .assert_not_found();

    Ok(())
}
