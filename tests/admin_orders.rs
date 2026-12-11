use app::models::{
    ActorType, FindingKind, OperationsFinding, Order, OrderEvent, OrderStatus, Payment, PaymentStatus, ProductionJob,
    ProductionRequest, SubjectType, User,
};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_with_mollie() -> Application {
    app::testing::configure()
        .with_env("MOLLIE_API_KEY", "test_key")
        .with_env("MOLLIE_WEBHOOK_SECRET", "a-webhook-secret-of-some-length")
        .create()
}

async fn open_finding(order_id: i64, kind: FindingKind) -> laravel::Result<OperationsFinding> {
    create!(OperationsFinding {
        kind,
        subject_type: SubjectType::Request,
        subject_id: order_id,
        order_id: order_id,
        since: laravel::now(),
        first_seen_at: laravel::now(),
        last_seen_at: laravel::now(),
    })
    .await
}

#[laravel::test]
async fn only_an_admin_reads_orders_and_findings(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let order = Order::factory().create().await?;

    app.get("/admin/orders").await.assert_redirect_to("/login");
    for url in [
        "/admin/orders".to_owned(),
        format!("/admin/orders/{}", order.id),
        "/admin/operations".to_owned(),
    ] {
        app.get(url).acting_as(&customer).await.assert_redirect_to("/");
    }
    app.post(format!("/admin/orders/{}/payment-recheck", order.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_order_list_filters_by_email_and_shows_where_each_order_stands(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let shipping = create!(Order::factory() { email: "Ada@Example.com", status: OrderStatus::Paid }).await?;
    create!(Order::factory() { email: "someone@example.com" }).await?;
    create!(ProductionRequest { order_id: shipping.id }).await?;
    create!(ProductionJob::factory().prepared() { order: &shipping }).await?;
    open_finding(shipping.id, FindingKind::ShipmentOverdue).await?;

    app.get("/admin/orders")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Orders/Index")
        .has_count("orders", 2)
        .equals("admin_menu_counts.unshipped_orders", 1)
        .equals("admin_menu_counts.open_findings", 1);

    app.get("/admin/orders?email=%20ada@example.COM%20")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("orders", 1)
        .equals("email", "ada@example.COM")
        .equals("orders.0.order_id", shipping.id)
        .equals("orders.0.shipping_status", "OPEN")
        .equals("orders.0.open_findings", 1);
    app.get(format!("/admin/orders?order={}", shipping.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("orders", 1)
        .equals("order", shipping.id)
        .equals("orders.0.order_id", shipping.id);

    Ok(())
}

#[laravel::test]
async fn the_timeline_shows_everything_known_about_one_order(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let order = Order::factory().create().await?;
    create!(Payment::factory() { order: &order, status: PaymentStatus::Expired }).await?;
    OrderEvent::record(order.id, app::models::OrderEventKind::Placed).await?;
    open_finding(order.id, FindingKind::PaymentUnresolved).await?;

    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Orders/Show")
        .equals("timeline.order.id", order.id)
        .equals("timeline.order.shipping_address.city", "München")
        .missing("timeline.order.access_token")
        .has_count("timeline.order.payments", 1)
        .equals("timeline.payment_status", "EXPIRED")
        .equals("timeline.production_request", json!(null))
        .has_count("timeline.events", 1)
        .has_count("timeline.findings", 1);
    app.get("/admin/orders/999999")
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn an_admin_rechecks_a_payment_and_is_recorded_as_its_cause(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let order = Order::factory().create().await?;
    let unpaid = Order::factory().create().await?;
    create!(Payment::factory() { order: &order, mollie_payment_id: "tr_recheck" }).await?;
    let _http = client::fake().prevent_stray_requests().with(
        "api.mollie.com/v2/payments/tr_recheck",
        json!({
            "id": "tr_recheck",
            "status": "paid",
            "amount": { "currency": "EUR", "value": "24.80" },
        }),
    );
    let timeline = format!("/admin/orders/{}", order.id);

    app.post(format!("{timeline}/payment-recheck"))
        .acting_as(&admin)
        .from(&timeline)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Orders/Show")
        .flash("recheck", json!({ "status": "PAID", "payment_status": "PAID" }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    let changed = OrderEvent::first_where(OrderEvent::kind.eq("PAYMENT_STATUS_CHANGED"))
        .await?
        .unwrap();
    assert_eq!(
        (changed.actor_type, changed.actor_id, changed.cause.as_deref()),
        (ActorType::System, Some(admin.id), Some("ADMIN_RECHECK"))
    );

    app.post(format!("/admin/orders/{}/payment-recheck", unpaid.id))
        .acting_as(&admin)
        .from(&format!("/admin/orders/{}", unpaid.id))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "The order has no payment.");

    Ok(())
}

#[laravel::test]
async fn the_operations_page_lists_open_or_recently_resolved_findings(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let order = Order::factory().create().await?;
    open_finding(order.id, FindingKind::PaymentUnresolved).await?;
    create!(OperationsFinding {
        kind: FindingKind::DeliveryStalled,
        subject_type: SubjectType::Delivery,
        subject_id: 1,
        order_id: order.id,
        since: laravel::now(),
        first_seen_at: laravel::now(),
        last_seen_at: laravel::now(),
        resolved_at: laravel::now(),
    })
    .await?;

    app.get("/admin/operations")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Operations/Index")
        .has_count("findings", 1)
        .equals("findings.0.kind", "PAYMENT_UNRESOLVED")
        .equals("resolved", false)
        .equals("last_scan_at", json!(null));
    app.get("/admin/operations?resolved=true")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("findings", 1)
        .equals("findings.0.kind", "DELIVERY_STALLED");

    Ok(())
}
