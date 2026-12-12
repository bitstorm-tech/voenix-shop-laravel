use app::models::{
    CreateState, MailKind, Mug, MugVariant, Order, OrderEvent, OrderItem, PaidBy, PrintImage, ProductionChannel,
    ProductionDelivery, ProductionDestination, ProductionJob, ProductionJobItem, ProductionRequest,
    ProductionSpodOrder, RemoteState, ShippingCarrier, SpodAppearance, SpodArticle, SpodVariant, Supplier, User,
    sha256_hex,
};
use app::support::catalog::ArticleType;
use app::support::production;
use app::testing::{outbox, outbox_html};
use laravel::db;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;

const WEBHOOK: &str = "/api/production/webhooks/spod/spod-webhook-secret-for-tests-0123456789";
const SPOD: &str = "https://rest.spod-staging.com";

fn app_with_alerts() -> Application {
    app::testing::configure()
        .with_env("OPERATIONS_ALERT_EMAIL", "ops@example.com")
        .create()
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 30, 30, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

/// A paid order of one mug line whose print image exists, routed to `supplier_id` today.
async fn mug_order(supplier_id: Option<i64>, quantity: i32) -> laravel::Result<Order> {
    let order = create!(Order::factory() { phone: "+491701234567" }).await?;
    add_mug(&order, supplier_id, 1, quantity).await?;
    db::transaction(async |_| Order::mark_paid(order.id, PaidBy::FreeOrder).await).await?;

    Ok(order)
}

async fn add_mug(order: &Order, supplier_id: Option<i64>, position: i32, quantity: i32) -> laravel::Result<PrintImage> {
    let mug = create!(Mug::factory().complete() { supplier_id: supplier_id }).await?;
    let variant = create!(MugVariant::factory() { mug: &mug, name: "Weiß" }).await?;
    let image = PrintImage::factory().create().await?;
    storage::put(&image.path(), png(40, 20)).await?;
    create!(OrderItem::factory() {
        order: order,
        position: position,
        print_image: &image,
        article_type: ArticleType::Mug,
        article_id: mug.id,
        variant_id: variant.id,
        article_name: mug.name.clone(),
        variant_name: "Weiß",
        supplier_article_number: format!("MUG-{position}"),
        quantity: quantity,
    })
    .await?;
    Ok(image)
}

/// A prepared SFTP job with one packing line whose order belongs to `supplier`.
async fn prepared_job(supplier: &Supplier) -> laravel::Result<ProductionJob> {
    let job = create!(ProductionJob::factory().prepared() { supplier: supplier }).await?;
    create!(ProductionJobItem {
        production_job_id: job.id,
        position: 1,
        article_name: "Tasse",
        variant_name: "Weiß",
        quantity: 2,
    })
    .await?;

    Ok(job)
}

#[laravel::test]
async fn a_paid_order_is_split_rendered_and_its_upload_retried(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let supplier = Supplier::factory().create().await?;
    let destination = create!(ProductionDestination::factory() {
        supplier: &supplier,
        host: "127.0.0.1",
        port: 1,
        timeout_seconds: 2,
        notification_email: "producer@example.com",
    })
    .await?;
    let order = mug_order(Some(supplier.id), 2).await?;

    production::run().await?;

    let request = ProductionRequest::first_where(ProductionRequest::order_id.eq(order.id))
        .await?
        .expect("the paid transition requested production");
    assert!(request.processed_at.is_some());
    let job = ProductionJob::first_where(ProductionJob::order_id.eq(order.id))
        .await?
        .expect("one job per supplier");
    assert_eq!(
        (job.supplier_id, job.fulfillment_channel, job.file_name.as_str()),
        (
            supplier.id,
            ProductionChannel::Sftp,
            format!("ORD-{}.pdf", order.id).as_str()
        )
    );
    assert!(job.prepared_at.is_some());
    let pdf = job.artifact().await?.expect("the stored PDF matches its digest");
    assert!(pdf.starts_with(b"%PDF"));
    let items = ProductionJobItem::query().get().await?;
    assert_eq!(
        (
            items.len(),
            items[0].quantity,
            items[0].supplier_article_number.as_deref()
        ),
        (1, 2, Some("MUG-1"))
    );
    let delivery = ProductionDelivery::query().first().await?.expect("one delivery");
    assert_eq!(delivery.production_destination_id, destination.id);
    assert_eq!(
        (delivery.attempt_count, delivery.last_error_code.as_deref()),
        (1, Some("CONNECTION_FAILED"))
    );
    assert!(delivery.delivered_at.is_none());
    // The upload itself needs a live SFTP server; the producer hears of an accepted upload only.
    assert!(outbox(MailKind::ProducerPdfNotification).await?.is_empty());

    production::run().await?;
    assert_eq!(ProductionJob::query().count().await?, 1);
    assert_eq!(ProductionDelivery::find_or_fail(delivery.id).await?.attempt_count, 2);

    Ok(())
}

#[laravel::test]
async fn an_unreadable_secret_fails_its_delivery_and_spares_the_next(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut deliveries = Vec::new();
    for _ in 0..2 {
        let supplier = Supplier::factory().create().await?;
        let destination = create!(ProductionDestination::factory() {
            supplier: &supplier,
            host: "127.0.0.1",
            port: 1,
            timeout_seconds: 2,
        })
        .await?;
        mug_order(Some(supplier.id), 1).await?;
        deliveries.push(destination.id);
    }
    production::run().await?;
    // As after an `APP_KEY` change without the old key.
    let unreadable = deliveries[0];
    db::query!("UPDATE production_destinations SET secret = 'unreadable' WHERE id = {unreadable}")
        .update()
        .await?;

    production::run().await?;

    let mut codes = Vec::new();
    for destination_id in deliveries {
        let delivery =
            ProductionDelivery::first_where(ProductionDelivery::production_destination_id.eq(destination_id))
                .await?
                .expect("one delivery per destination");
        codes.push((delivery.attempt_count, delivery.last_error_code));
    }
    assert_eq!(
        codes,
        [
            (2, Some("DELIVERY_FAILED".to_owned())),
            (2, Some("CONNECTION_FAILED".to_owned()))
        ]
    );

    Ok(())
}

#[laravel::test]
async fn a_line_without_a_supplier_holds_the_whole_order(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let order = mug_order(None, 1).await?;

    production::run().await?;

    let request = ProductionRequest::first_where(ProductionRequest::order_id.eq(order.id))
        .await?
        .unwrap();
    assert_eq!(request.last_error_code.as_deref(), Some("ITEM_WITHOUT_SUPPLIER"));
    assert!(request.processed_at.is_none());
    assert_eq!(ProductionJob::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_supplier_ships_its_own_job_and_the_customer_hears_of_it(app: Application) -> laravel::Result<()> {
    let supplier = Supplier::factory().create().await?;
    let login = User::factory().supplier_login(supplier.id).create().await?;
    let job = prepared_job(&supplier).await?;
    let foreign = prepared_job(&Supplier::factory().create().await?).await?;

    app.get("/supplier/production-jobs")
        .acting_as(&login)
        .await
        .assert_header_contains("cache-control", "no-store")
        .assert_inertia()
        .component("Supplier/ProductionJobs/Index")
        .has_count("jobs", 1)
        .equals("jobs.0.job_id", job.id)
        .equals("jobs.0.items.0.quantity", 2);
    app.post(format!("/production-jobs/{}/shipment", foreign.id))
        .acting_as(&login)
        .json(json!({}))
        .await
        .assert_not_found();

    app.post(format!("/production-jobs/{}/shipment", job.id))
        .acting_as(&login)
        .json(json!({ "carrier": "DHL", "tracking_number": " 00340 " }))
        .await
        .assert_redirect();
    app.post(format!("/production-jobs/{}/shipment", job.id))
        .acting_as(&login)
        .json(json!({ "carrier": "DPD" }))
        .await
        .assert_redirect();

    let shipped = ProductionJob::find_or_fail(job.id).await?;
    assert!(shipped.shipped_at.is_some());
    assert_eq!(
        (
            shipped.shipping_carrier,
            shipped.tracking_number.as_deref(),
            shipped.shipped_by_user_id
        ),
        (Some(ShippingCarrier::Dhl), Some("00340"), Some(login.id))
    );
    let order = Order::find_or_fail(job.order_id).await?;
    let notifications = outbox(MailKind::ShippingNotification).await?;
    assert_eq!(notifications.len(), 1);
    assert_eq!(
        (notifications[0].recipients.as_str(), notifications[0].order_id),
        (order.email.as_str(), Some(order.id))
    );
    assert!(outbox_html(&notifications[0]).contains("verfolgen.html?piececode=00340"));
    let event = OrderEvent::first_where(OrderEvent::order_id.eq(order.id))
        .await?
        .unwrap();
    assert_eq!(event.kind, "JOB_SHIPPED");
    assert_eq!(event.actor_id, Some(login.id));

    Ok(())
}

#[laravel::test]
async fn a_person_cannot_ship_a_job_before_its_document_exists(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let job = ProductionJob::factory().create().await?;

    app.post(format!("/production-jobs/{}/shipment", job.id))
        .acting_as(&admin)
        .json(json!({ "tracking_number": "a\u{7}b" }))
        .await
        .assert_invalid(&["tracking_number"]);
    app.post(format!("/production-jobs/{}/shipment", job.id))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_redirect();

    assert!(ProductionJob::find_or_fail(job.id).await?.shipped_at.is_none());
    assert!(outbox(MailKind::ShippingNotification).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_document_is_handed_out_only_while_it_matches_its_digest(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let supplier = Supplier::factory().create().await?;
    let login = User::factory().supplier_login(supplier.id).create().await?;
    let mut job = prepared_job(&supplier).await?;
    update!(job {
        content_sha256: sha256_hex(b"%PDF-1.7")
    })
    .await?;
    storage::put(&job.artifact_path(), b"%PDF-1.7".to_vec()).await?;

    let download = app
        .get(format!("/production-jobs/{}/document", job.id))
        .acting_as(&login)
        .await;
    download.assert_ok();
    assert_eq!(download.text(), "%PDF-1.7");
    let other = Supplier::factory().create().await?;
    let foreign_login = User::factory().supplier_login(other.id).create().await?;
    app.get(format!("/production-jobs/{}/document", job.id))
        .acting_as(&foreign_login)
        .await
        .assert_not_found();

    storage::put(&job.artifact_path(), b"tampered".to_vec()).await?;
    app.get(format!("/production-jobs/{}/document", job.id))
        .acting_as(&login)
        .await
        .assert_redirect();
    app.get(format!("/production-jobs/{}/document", job.id))
        .acting_as(&User::factory().create().await?)
        .await
        .assert_not_found();

    Ok(())
}

/// A SPOD supplier with a staging destination, one T-shirt variant, and a paid order of it.
async fn spod_order() -> laravel::Result<(Order, i64)> {
    let supplier = Supplier::factory().create().await?;
    let destination = create!(ProductionDestination::factory().spod() { supplier: &supplier, secret: "token" }).await?;
    let article = create!(SpodArticle::factory() {
        supplier: &supplier,
        production_destination: &destination,
    })
    .await?;
    let black = create!(SpodAppearance::factory() { spod_article: &article, color_name: "Black" }).await?;
    let variant = create!(SpodVariant::factory() {
        spod_article: &article,
        spod_appearance: &black,
        size_label: "M",
        size_id: 3,
    })
    .await?;
    let order = create!(Order::factory() { phone: "+491701234567" }).await?;
    let image = PrintImage::factory().create().await?;
    storage::put(&image.path(), png(30, 30)).await?;
    create!(OrderItem::factory() {
        order: &order,
        print_image: &image,
        article_type: ArticleType::Spod,
        article_id: article.id,
        variant_id: variant.id,
        article_name: "Shirt",
        variant_name: "Black / M",
        spod_hotspot: "MEDIUM_FRONT",
        quantity: 2,
        price_cents: 2490,
    })
    .await?;
    db::transaction(async |_| Order::mark_paid(order.id, PaidBy::FreeOrder).await).await?;

    Ok((order, black.spreadconnect_appearance_id))
}

#[laravel::test]
async fn a_spod_job_is_ordered_once_and_confirmed(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (order, appearance_id) = spod_order().await?;
    let http = client::fake()
        .prevent_stray_requests()
        .with(&format!("{SPOD}/productTypes/812"), json!({}))
        .with(&format!("{SPOD}/designs/upload"), json!({ "designId": "design-1" }))
        .with(&format!("{SPOD}/orders"), json!({ "id": 4711 }))
        .with(&format!("{SPOD}/orders/4711"), json!({ "state": "NEW" }))
        .with(&format!("{SPOD}/orders/4711/confirm"), json!({}));

    production::run().await?;

    let job = ProductionJob::first_where(ProductionJob::order_id.eq(order.id))
        .await?
        .unwrap();
    assert_eq!(job.fulfillment_channel, ProductionChannel::Spod);
    assert!(job.prepared_at.is_some());
    assert!(job.generated_at.is_none());
    let remote = ProductionSpodOrder::query().first().await?.unwrap();
    assert_eq!(
        (
            remote.external_reference.as_deref(),
            remote.create_state,
            remote.remote_state
        ),
        (Some("4711"), CreateState::Created, Some(RemoteState::Confirmed))
    );
    http.assert_sent(|request| {
        let body = request.data();
        request.url() == format!("{SPOD}/orders")
            && body["state"] == "NEW"
            && body["externalOrderReference"] == format!("ORD-{}-JOB-{}", order.id, job.id)
            && body["oneTimeItems"][0]["quantityItems"][0]["sizeId"] == 3
            && body["oneTimeItems"][0]["quantityItems"][0]["appearanceId"] == appearance_id
            && body["oneTimeItems"][0]["customerPricePerItem"]["amount"] == 24.9
    });

    production::run().await?;
    assert_eq!(
        http.recorded()
            .iter()
            .filter(|(request, _)| request.url() == format!("{SPOD}/orders"))
            .count(),
        1
    );

    Ok(())
}

#[laravel::test]
async fn a_blocked_spod_job_stays_unalerted_while_nobody_could_be_told(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    spod_order().await?;
    let _http = client::fake()
        .prevent_stray_requests()
        .with(&format!("{SPOD}/productTypes/812"), json!({}))
        .with(&format!("{SPOD}/designs/upload"), json!({ "designId": "design-1" }))
        .with(&format!("{SPOD}/orders"), 400);

    production::run().await?;

    let remote = ProductionSpodOrder::query().first().await?.unwrap();
    assert_eq!(remote.last_error_code.as_deref(), Some("ORDER_CREATE_REJECTED"));
    assert_eq!(remote.blocked_alerted_at, None);
    assert!(outbox(MailKind::SpodOpsAlert).await?.is_empty());

    Ok(())
}

#[laravel::test(app = app_with_alerts)]
async fn two_unanswered_creations_quarantine_the_job_until_an_admin_releases_it(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let admin = User::factory().admin().create().await?;
    let (order, _) = spod_order().await?;
    let http = client::fake()
        .prevent_stray_requests()
        .with(&format!("{SPOD}/productTypes/812"), json!({}))
        .with(&format!("{SPOD}/designs/upload"), json!({ "designId": "design-1" }))
        .with(&format!("{SPOD}/orders"), 503);

    production::run().await?;
    production::run().await?;
    production::run().await?;

    let job = ProductionJob::first_where(ProductionJob::order_id.eq(order.id))
        .await?
        .unwrap();
    let remote = ProductionSpodOrder::query().first().await?.unwrap();
    assert_eq!(
        (remote.create_state, remote.create_ambiguous_count),
        (CreateState::OutcomeUnknown, 2)
    );
    assert_eq!(outbox(MailKind::SpodOpsAlert).await?.len(), 1);
    assert_eq!(
        http.recorded()
            .iter()
            .filter(|(request, _)| request.url() == format!("{SPOD}/orders"))
            .count(),
        2
    );

    app.post(format!("/admin/production-jobs/{}/spod-release", job.id))
        .acting_as(&admin)
        .json(json!({ "decision": "CREATED", "external_reference": "4711", "confirmation": "ORD-0" }))
        .await
        .assert_invalid(&["confirmation"]);
    app.post(format!("/admin/production-jobs/{}/spod-release", job.id))
        .acting_as(&admin)
        .json(json!({
            "decision": "CREATED",
            "external_reference": "47\u{0}11",
            "confirmation": format!("ORD-{}-JOB-{}", order.id, job.id),
        }))
        .await
        .assert_invalid_messages(&[("external_reference", "control characters")]);
    app.post(format!("/admin/production-jobs/{}/spod-release", job.id))
        .acting_as(&admin)
        .json(json!({
            "decision": "CREATED",
            "external_reference": "4711",
            "confirmation": format!("ORD-{}-JOB-{}", order.id, job.id),
        }))
        .await
        .assert_redirect();

    let released = ProductionSpodOrder::query().first().await?.unwrap();
    assert_eq!(
        (
            released.create_state,
            released.external_reference.as_deref(),
            released.create_ambiguous_count
        ),
        (CreateState::Created, Some("4711"), 0)
    );
    assert!(
        OrderEvent::first_where(OrderEvent::kind.eq("SPOD_JOB_RELEASED") & OrderEvent::actor_id.eq(admin.id))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test(app = app_with_alerts)]
async fn the_partners_webhook_ships_and_cancels_spod_jobs(app: Application) -> laravel::Result<()> {
    let job = create!(ProductionJob::factory() { fulfillment_channel: ProductionChannel::Spod }).await?;
    create!(ProductionSpodOrder {
        production_job_id: job.id,
        external_reference: "4711",
        create_state: CreateState::Created,
    })
    .await?;
    let cancelled = json!({ "eventType": "Order.cancelled", "data": { "order": { "id": 4711 } } });

    app.post("/api/production/webhooks/spod/wrong-secret")
        .json(cancelled.clone())
        .await
        .assert_forbidden();
    app.post(WEBHOOK).json(cancelled.clone()).await.assert_status(202);
    app.post(WEBHOOK).json(cancelled).await.assert_status(202);
    assert_eq!(
        ProductionSpodOrder::query().first().await?.unwrap().remote_state,
        Some(RemoteState::Cancelled)
    );
    assert_eq!(outbox(MailKind::SpodOpsAlert).await?.len(), 1);

    app.post(WEBHOOK)
        .json(json!({
            "eventType": "Shipment.sent",
            "data": { "shipment": {
                "externalOrderReference": format!("ORD-{}-JOB-{}", job.order_id, job.id),
                "orderId": "4711",
                "shipping": { "type": { "company": "Deutsche Post" } },
                "tracking": [{ "code": "RR123", "url": "https://evil.example" }],
            } },
        }))
        .await
        .assert_status(202);
    app.post(WEBHOOK)
        .json(json!({ "eventType": "Order.processed" }))
        .await
        .assert_status(202);

    let shipped = ProductionJob::find_or_fail(job.id).await?;
    assert!(shipped.prepared_at.is_some() && shipped.shipped_at.is_some());
    assert_eq!(
        (
            shipped.shipped_by_channel,
            shipped.shipping_carrier,
            shipped.shipping_carrier_reported.as_deref()
        ),
        (
            Some(ProductionChannel::Spod),
            Some(ShippingCarrier::DeutschePost),
            Some("Deutsche Post")
        )
    );
    assert_eq!(outbox(MailKind::ShippingNotification).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_customer_sees_each_package_of_a_paid_order(_app: Application) -> laravel::Result<()> {
    let order = Order::factory().create().await?;
    ProductionRequest::request(order.id).await?;
    let open = create!(ProductionJob::factory().prepared() { order: &order }).await?;
    create!(ProductionJob::factory().prepared() {
        order: &order,
        shipped_at: laravel::now(),
        shipping_carrier: ShippingCarrier::Gls,
        tracking_number: "77",
    })
    .await?;

    let view = app::support::orders::view(order.clone()).await?;
    let json = serde_json::to_value(&view)?;
    assert_eq!(json["shipping_status"], "PARTIALLY_SHIPPED");
    assert_eq!(json["shipments"][0]["carrier_name"], "GLS");
    assert_eq!(
        json["shipments"][0]["tracking_url"],
        "https://gls-group.com/DE/de/paketverfolgung?match=77"
    );

    let mut open = open;
    update!(open {
        shipped_at: laravel::now()
    })
    .await?;
    let json = serde_json::to_value(app::support::orders::view(order).await?)?;
    assert_eq!(json["shipping_status"], "SHIPPED");

    Ok(())
}

#[laravel::test]
async fn each_production_pdf_uses_only_its_suppliers_order_lines(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let admin = User::factory().admin().create().await?;
    let first = Supplier::factory().create().await?;
    let second = Supplier::factory().create().await?;
    let order = Order::factory().create().await?;
    let image = add_mug(&order, Some(first.id), 1, 1).await?;
    add_mug(&order, Some(second.id), 2, 2).await?;
    let timeline = format!("/admin/orders/{}", order.id);
    app.get(&timeline)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("production_supplier_ids", json!([first.id, second.id]));

    for supplier in [&first, &second] {
        app.get(format!("{timeline}/production-pdfs/{}", supplier.id))
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_download(&format!("ORD-{}-supplier-{}.pdf", order.id, supplier.id));
    }

    storage::delete(&image.path()).await?;
    app.get(format!("{timeline}/production-pdfs/{}", first.id))
        .acting_as(&admin)
        .from(&timeline)
        .await
        .assert_redirect_to(&timeline);
    app.get(format!("{timeline}/production-pdfs/{}", second.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_download(&format!("ORD-{}-supplier-{}.pdf", order.id, second.id));

    Ok(())
}

#[laravel::test]
async fn an_admin_renders_each_suppliers_pdf_from_the_order_as_it_is_now(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;
    let order = mug_order(Some(supplier.id), 1).await?;
    let url = format!("/admin/orders/{}/production-pdfs/{}", order.id, supplier.id);

    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("production_supplier_ids", json!([supplier.id]));
    let download = app.get(&url).acting_as(&admin).await;
    download
        .assert_ok()
        .assert_download(&format!("ORD-{}-supplier-{}.pdf", order.id, supplier.id))
        .assert_header("cache-control", "no-store");
    assert!(download.text().starts_with("%PDF"));
    assert_eq!(
        ProductionJob::query().count().await?,
        0,
        "nothing is generated or stored"
    );

    let (spod, _) = spod_order().await?;
    let spod_supplier = SpodArticle::query().first().await?.unwrap().supplier_id;
    let download = app
        .get(format!("/admin/orders/{}/production-pdfs/{spod_supplier}", spod.id))
        .acting_as(&admin)
        .await;
    download.assert_ok();
    assert!(download.text().starts_with("%PDF"));

    app.get(format!("/admin/orders/{}/production-pdfs/{}", order.id, spod_supplier))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get(&url)
        .acting_as(&User::factory().create().await?)
        .await
        .assert_redirect_to("/");

    let line = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .first()
        .await?
        .unwrap();
    storage::delete(&PrintImage::find_or_fail(line.print_image_id).await?.path()).await?;
    app.get(&url)
        .acting_as(&admin)
        .header("referer", format!("/admin/orders/{}", order.id))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Orders/Show")
        .flash("toast", "An ordered item has no usable production image.");

    Ok(())
}

#[laravel::test]
async fn an_order_with_a_line_without_a_supplier_offers_no_production_pdf(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let order = mug_order(None, 1).await?;

    app.get(format!("/admin/orders/{}", order.id))
        .acting_as(&User::factory().admin().create().await?)
        .await
        .assert_inertia()
        .equals("production_supplier_ids", json!(null));

    Ok(())
}

/// Stops the production of the job's order the way an admin's cancellation does.
async fn stop(order_id: i64) -> laravel::Result<()> {
    if ProductionRequest::first_where(ProductionRequest::order_id.eq(order_id))
        .await?
        .is_none()
    {
        create!(ProductionRequest {
            order_id: order_id,
            processed_at: laravel::now()
        })
        .await?;
    }
    db::transaction(async |_| ProductionRequest::cancel(order_id).await).await
}

#[laravel::test]
async fn a_cancelled_orders_production_stands_still_but_can_still_be_shipped(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake().prevent_stray_requests();
    let supplier = Supplier::factory().create().await?;
    let login = User::factory().supplier_login(supplier.id).create().await?;
    let admin = User::factory().admin().create().await?;
    create!(ProductionDestination::factory() { supplier: &supplier, host: "127.0.0.1", port: 1 }).await?;
    let unsplit = mug_order(Some(supplier.id), 1).await?;
    let ungenerated = create!(ProductionJob::factory() { supplier: &supplier }).await?;
    let undelivered = prepared_job(&supplier).await?;
    let delivery = create!(ProductionDelivery {
        production_job_id: undelivered.id,
        production_destination_id: ProductionDestination::query().first().await?.unwrap().id,
    })
    .await?;
    let unsubmitted = create!(ProductionJob::factory() {
        supplier: &supplier,
        fulfillment_channel: ProductionChannel::Spod,
    })
    .await?;
    for order_id in [
        unsplit.id,
        ungenerated.order_id,
        undelivered.order_id,
        unsubmitted.order_id,
    ] {
        stop(order_id).await?;
    }

    production::run().await?;

    let request = ProductionRequest::first_where(ProductionRequest::order_id.eq(unsplit.id))
        .await?
        .unwrap();
    assert_eq!((request.attempt_count, request.processed_at), (0, None));
    assert_eq!(
        ProductionJob::query()
            .filter(ProductionJob::order_id.eq(unsplit.id))
            .count()
            .await?,
        0
    );
    let ungenerated = ProductionJob::find_or_fail(ungenerated.id).await?;
    assert_eq!(
        (ungenerated.generation_attempt_count, ungenerated.generated_at),
        (0, None)
    );
    assert_eq!(ProductionDelivery::find_or_fail(delivery.id).await?.attempt_count, 0);
    assert_eq!(ProductionSpodOrder::query().count().await?, 0);
    http.assert_sent_count(0);

    app.get("/supplier/production-jobs")
        .acting_as(&login)
        .await
        .assert_inertia()
        .has_count("jobs", 0);
    app.get("/admin/production-jobs")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("jobs", 0);
    assert_eq!(production::shipping::unshipped_order_count().await?, 0);

    app.post(format!("/production-jobs/{}/shipment", undelivered.id))
        .acting_as(&login)
        .json(json!({ "carrier": "DHL" }))
        .await
        .assert_redirect();
    assert!(ProductionJob::find_or_fail(undelivered.id).await?.shipped_at.is_some());
    app.get("/supplier/production-jobs?status=SHIPPED")
        .acting_as(&login)
        .await
        .assert_inertia()
        .has_count("jobs", 1);

    Ok(())
}
