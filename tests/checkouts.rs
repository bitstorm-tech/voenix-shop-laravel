use app::models::MailKind;
use app::models::{
    ArticleCategory, Cart, CartStatus, Country, DiscountType, Mug, MugVariant, Order, OrderEvent, OrderItem,
    OrderStatus, Payment, PaymentStatus, Price, Promotion, PromotionRedemption, PromotionReservation, SpodArticle,
    SpodVariant, User, Vat,
};
use app::testing::{outbox, outbox_html};
use laravel::db;
use laravel::http::Method;
use laravel::http::client::{self, Attachment};
use laravel::mail;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

const SECRET: &str = "a-webhook-secret-of-some-length";

fn app_with_mollie() -> Application {
    app::testing::configure()
        .with_env("MOLLIE_API_KEY", "test_key")
        .with_env("MOLLIE_WEBHOOK_SECRET", SECRET)
        .create()
}

fn mollie_payment(id: &str, status: &str, value: &str) -> Value {
    json!({
        "id": id,
        "status": status,
        "amount": { "currency": "EUR", "value": value },
        "_links": { "checkout": { "href": format!("https://www.mollie.com/checkout/{id}") } },
    })
}

async fn germany() -> laravel::Result<Country> {
    let mut germany = Country::shipping_to("DE")
        .await?
        .expect("the migration ships to Germany");
    update!(germany {
        shipping_cost_cents: 490,
        free_shipping_threshold_cents: 5000,
    })
    .await?;

    Ok(germany)
}

async fn mug_on_sale(price_cents: i32) -> laravel::Result<MugVariant> {
    let price = create!(Price::factory() { sales_total_input_cents: price_cents }).await?;
    let mug = create!(Mug::factory().complete() { active: true, price_id: price.id }).await?;

    create!(MugVariant::factory() { mug: &mug, name: "White" }).await
}

/// A guest with one line of `quantity` units in the cart; the response carries the guest cookie.
async fn guest_cart(app: &Application, variant: &MugVariant, quantity: i32) -> TestResponse {
    app.post("/cart/items")
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form([
            ("article_type", "MUG".to_owned()),
            ("article_id", variant.mug_id.to_string()),
            ("variant_id", variant.id.to_string()),
            ("quantity", quantity.to_string()),
        ])
        .await
}

fn address(country: &str) -> Value {
    json!({
        "first_name": "Ada",
        "last_name": "Lovelace",
        "street": "Musterweg",
        "house_number": "12a",
        "postal_code": "80331",
        "city": "München",
        "country": country,
        "email": "ada@example.com",
        "phone": "",
    })
}

fn checkout_body() -> Value {
    json!({ "shipping_address": address("de"), "billing_address": null })
}

async fn only_order() -> laravel::Result<Order> {
    Order::query().first().await?.ok_or_else(|| laravel::abort(404))
}

#[laravel::test(app = app_with_mollie)]
async fn a_guest_pays_the_cart_at_mollie(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    germany().await?;
    let variant = mug_on_sale(1990).await?;
    let cart = guest_cart(&app, &variant, 1).await;
    let http = client::fake().prevent_stray_requests().with(
        "api.mollie.com/v2/payments",
        mollie_payment("tr_first", "open", "24.80"),
    );

    let placed = app
        .post("/checkout")
        .with_cookies_from(&cart)
        .json(checkout_body())
        .await;

    placed.assert_redirect_to("https://www.mollie.com/checkout/tr_first");
    let order = only_order().await?;
    assert_eq!(order.status, OrderStatus::Pending);
    assert_eq!(
        (
            order.subtotal_cents,
            order.shipping_cost_cents,
            order.discount_cents,
            order.total_cents
        ),
        (1990, 490, 0, 2480)
    );
    assert_eq!(order.shipping_address.country, "DE");
    assert_eq!(order.billing_address, order.shipping_address);
    assert_eq!(
        (order.email.as_str(), order.phone.as_deref()),
        ("ada@example.com", None)
    );
    assert_eq!(order.access_token.len(), 43);
    let items = order.order_items().get().await?;
    assert_eq!(items.len(), 1);
    assert_eq!(
        (
            items[0].variant_name.as_str(),
            items[0].price_cents,
            items[0].print_template_width_mm,
            items[0].vat_percent
        ),
        ("White", 1990, Some(200), 19)
    );
    let payment = Payment::query().first().await?.ok_or_else(|| laravel::abort(404))?;
    assert_eq!(
        (payment.mollie_payment_id.as_str(), payment.status, payment.amount_cents),
        ("tr_first", PaymentStatus::Open, 2480)
    );
    let kinds: Vec<String> = OrderEvent::query()
        .order_by(OrderEvent::id)
        .pluck(OrderEvent::kind)
        .await?;
    assert_eq!(kinds, ["ORDER_PLACED", "PAYMENT_STARTED"]);
    assert_eq!(Cart::find_or_fail(order.cart_id).await?.status, CartStatus::CheckedOut);
    http.assert_sent(|request| {
        let body = request.data();
        request.has_header("authorization", "Bearer test_key")
            && request.header("idempotency-key").is_some()
            && body["amount"] == json!({ "currency": "EUR", "value": "24.80" })
            && body["description"] == format!("Order #{}", order.id)
            && body["redirectUrl"]
                .as_str()
                .is_some_and(|url| url.ends_with(&format!("/order-confirmation?orderId={}", order.id)))
            && body["webhookUrl"]
                .as_str()
                .is_some_and(|url| url.ends_with(&format!("/api/payments/webhook/{SECRET}")))
            && body["shippingAddress"]["streetAndNumber"] == "Musterweg 12a"
            && body["shippingAddress"].get("phone").is_none()
            && body["metadata"]["orderId"] == order.id
    });
    // The customer may still abort at Mollie; the confirmation waits for the payment.
    assert!(outbox(MailKind::OrderConfirmation).await?.is_empty());

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_free_order_is_paid_without_mollie(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    let _http = client::fake().prevent_stray_requests();
    germany().await?;
    let variant = mug_on_sale(1990).await?;
    let promotion = create!(Promotion::factory() {
        coupon_code: "GRATIS",
        discount_type: DiscountType::Percentage,
        discount_value: Decimal::from(100),
        usage_limit_total: 1,
    })
    .await?;
    let cart = guest_cart(&app, &variant, 1).await;
    app.post("/cart/promotion")
        .with_cookies_from(&cart)
        .form([("promotion_code", "gratis")])
        .await
        .assert_redirect();

    let placed = app
        .post("/checkout")
        .with_cookies_from(&cart)
        .json(checkout_body())
        .await;

    let order = only_order().await?;
    placed.assert_redirect_to(format!("/order-confirmation?orderId={}", order.id));
    assert_eq!(
        (order.status, order.total_cents, order.discount_cents),
        (OrderStatus::Paid, 0, 2480)
    );
    let redemption = PromotionRedemption::query()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    assert_eq!((redemption.promotion_id, redemption.order_id), (promotion.id, order.id));
    assert_eq!(PromotionReservation::query().count().await?, 0);
    assert_eq!(Cart::find_or_fail(order.cart_id).await?.status, CartStatus::CheckedOut);
    let confirmations = outbox(MailKind::OrderConfirmation).await?;
    assert_eq!(confirmations.len(), 1);
    let html = outbox_html(&confirmations[0]);
    assert!(html.contains("White") && html.contains("19,90 €") && html.contains("Gesamtbetrag: 0,00 €"));

    Ok(())
}

#[laravel::test]
async fn no_cache_keeps_a_customers_cart_checkout_or_orders(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let cart = guest_cart(&app, &mug_on_sale(1990).await?, 1).await;

    for page in ["/cart", "/checkout", "/orders", "/order-confirmation?orderId=1"] {
        app.get(page)
            .with_cookies_from(&cart)
            .await
            .assert_ok()
            .assert_header("cache-control", "no-store");
    }

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_payment_the_shop_cannot_record_is_cancelled_at_mollie(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    germany().await?;
    let variant = mug_on_sale(1990).await?;
    create!(Payment::factory() { mollie_payment_id: "tr_taken" }).await?;
    let cart = guest_cart(&app, &variant, 1).await;
    let http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/v2/payments/tr_taken", client::response().status(204))
        .with(
            "api.mollie.com/v2/payments",
            mollie_payment("tr_taken", "open", "24.80"),
        );

    app.post("/checkout")
        .with_cookies_from(&cart)
        .json(checkout_body())
        .await;

    http.assert_sent(|request| request.method() == Method::DELETE && request.url().ends_with("/v2/payments/tr_taken"));
    assert_eq!(Payment::query().count().await?, 1);

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_refused_payment_gives_the_cart_back(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    germany().await?;
    let variant = mug_on_sale(1990).await?;
    create!(Promotion::factory() { coupon_code: "TEN", usage_limit_total: 1 }).await?;
    let cart = guest_cart(&app, &variant, 1).await;
    app.post("/cart/promotion")
        .with_cookies_from(&cart)
        .form([("promotion_code", "TEN")])
        .await;
    let _http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/*", client::response().status(503));

    app.post("/checkout")
        .with_cookies_from(&cart)
        .json(checkout_body())
        .await
        .assert_invalid_messages(&[("checkout", "PAYMENT_NOT_STARTED")]);

    let order = only_order().await?;
    assert_eq!(order.status, OrderStatus::Cancelled);
    assert_eq!(Cart::find_or_fail(order.cart_id).await?.status, CartStatus::Active);
    assert_eq!(PromotionReservation::query().count().await?, 0);
    assert_eq!(Payment::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_checkout_that_cannot_succeed_writes_nothing(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _http = client::fake().prevent_stray_requests();
    germany().await?;
    let variant = mug_on_sale(1990).await?;

    app.post("/checkout")
        .json(checkout_body())
        .await
        .assert_invalid_messages(&[("checkout", "CART_EMPTY")]);
    let cart = guest_cart(&app, &variant, 1).await;
    app.post("/checkout")
        .with_cookies_from(&cart)
        .json(json!({ "shipping_address": address("DK") }))
        .await
        .assert_invalid(&["shipping_address.country"]);
    app.post("/checkout")
        .with_cookies_from(&cart)
        .json(json!({ "shipping_address": { "first_name": "Ada" } }))
        .await
        .assert_invalid(&["shipping_address.last_name", "shipping_address.country"]);
    let mut without_email = address("DE");
    without_email["email"] = json!("");
    app.post("/checkout")
        .with_cookies_from(&cart)
        .json(json!({ "shipping_address": without_email }))
        .await
        .assert_invalid(&["shipping_address.email"]);

    assert_eq!(Order::query().count().await?, 0);

    Ok(())
}

async fn shirt_on_sale() -> laravel::Result<SpodVariant> {
    let reduced = create!(Vat::factory() { percent: 7 }).await?;
    let price = create!(Price::factory() { sales_total_input_cents: 2599, sales_vat: &reduced }).await?;
    let article = create!(SpodArticle::factory().measured() {
        active: true,
        article_category: ArticleCategory::factory(),
        price_id: price.id,
    })
    .await?;
    create!(SpodVariant::factory() { spod_article: &article, sku: "SKU-M" }).await
}

fn shirt_line(variant: &SpodVariant) -> [(&'static str, String); 4] {
    [
        ("article_type", "SPOD".to_owned()),
        ("article_id", variant.spod_article_id.to_string()),
        ("variant_id", variant.id.to_string()),
        ("quantity", "1".to_owned()),
    ]
}

#[laravel::test(app = app_with_mollie)]
async fn a_mixed_cart_requires_a_phone_and_discounts_shipping_too(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut austria = Country::shipping_to("AT")
        .await?
        .expect("the migration ships to Austria");
    update!(austria {
        shipping_cost_cents: 690,
        free_shipping_threshold_cents: None::<i32>
    })
    .await?;
    let mug = mug_on_sale(1999).await?;
    let shirt = shirt_on_sale().await?;
    let cart = guest_cart(&app, &mug, 2).await;
    app.post("/cart/items")
        .with_cookies_from(&cart)
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form(shirt_line(&shirt))
        .await
        .assert_redirect_to("/cart");
    create!(Promotion::factory() { coupon_code: "SOMMER" }).await?;
    app.post("/cart/promotion")
        .with_cookies_from(&cart)
        .form([("promotion_code", "Sommer")])
        .await
        .assert_redirect();

    let http = client::fake()
        .with("rest.spod-staging.com/stock/SKU-M", json!(11))
        .with(
            "api.mollie.com/v2/payments",
            mollie_payment("tr_mixed", "open", "65.58"),
        )
        .prevent_stray_requests();
    let mut body = json!({ "shipping_address": address("AT"), "billing_address": address("DE") });
    app.post("/checkout")
        .with_cookies_from(&cart)
        .json(body.clone())
        .await
        .assert_invalid(&["shipping_address.phone"]);
    app.assert_database_count("orders", 0).await;
    app.assert_database_count("promotion_reservations", 0).await;
    http.assert_not_sent(|request| request.method() == Method::POST);

    body["shipping_address"]["phone"] = json!("+43 1 23456789");
    app.post("/checkout")
        .with_cookies_from(&cart)
        .json(body)
        .await
        .assert_redirect_to("https://www.mollie.com/checkout/tr_mixed");
    let order = only_order().await?;
    assert_eq!(
        (
            order.subtotal_cents,
            order.shipping_cost_cents,
            order.discount_cents,
            order.total_cents
        ),
        (6597, 690, 729, 6558)
    );
    assert_eq!(order.shipping_address.country, "AT");
    assert_eq!(order.billing_address.country, "DE");
    let items = order.order_items().get().await?;
    let rates = app::support::invoice::vat_breakdown(&order, &items);
    assert_eq!(
        rates
            .iter()
            .map(|rate| (rate.percent, rate.net, rate.tax))
            .collect::<Vec<_>>(),
        [(19, 3339, 635), (7, 2415, 169)]
    );
    http.assert_sent(|request| request.method() == Method::POST && request.data()["amount"]["value"] == "65.58");

    Ok(())
}

#[laravel::test]
async fn a_checkout_refuses_a_line_sold_out_since_it_was_added(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    germany().await?;
    let variant = shirt_on_sale().await?;
    let cart = app
        .post("/cart/items")
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form(shirt_line(&variant))
        .await;
    let _http = client::fake()
        .with("rest.spod-staging.com/stock/SKU-M", json!(0))
        .prevent_stray_requests();
    let mut shipping = address("DE");
    shipping["phone"] = json!("+49 89 123456");

    app.post("/checkout")
        .with_cookies_from(&cart)
        .json(json!({ "shipping_address": shipping }))
        .await
        .assert_invalid_messages(&[("checkout", "CART_ITEM_UNAVAILABLE")]);

    assert_eq!(SpodVariant::find_or_fail(variant.id).await?.spod_stock, Some(0));
    assert_eq!(Order::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn the_last_coupon_unit_is_held_by_the_first_checkout(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    germany().await?;
    let variant = mug_on_sale(1990).await?;
    create!(Promotion::factory() { coupon_code: "ONCE", usage_limit_total: 1 }).await?;
    let first = guest_cart(&app, &variant, 1).await;
    let second = guest_cart(&app, &variant, 1).await;
    for cart in [&first, &second] {
        app.post("/cart/promotion")
            .with_cookies_from(cart)
            .form([("promotion_code", "ONCE")])
            .await;
    }
    let _http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/v2/payments", mollie_payment("tr_once", "open", "22.31"));

    app.post("/checkout")
        .with_cookies_from(&first)
        .json(checkout_body())
        .await
        .assert_redirect();
    app.post("/checkout")
        .with_cookies_from(&second)
        .json(checkout_body())
        .await
        .assert_invalid_messages(&[("checkout", "PROMOTION_TOTAL_EXHAUSTED")]);

    assert_eq!(PromotionReservation::query().count().await?, 1);
    assert_eq!(Order::query().count().await?, 1);

    Ok(())
}

async fn customer_with_cart(app: &Application, variant: &MugVariant) -> laravel::Result<User> {
    let customer = User::factory().create().await?;
    app.post("/cart/items")
        .acting_as(&customer)
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form([
            ("article_type", "MUG".to_owned()),
            ("article_id", variant.mug_id.to_string()),
            ("variant_id", variant.id.to_string()),
            ("quantity", "1".to_owned()),
        ])
        .await
        .assert_redirect();

    Ok(customer)
}

fn refuse_profile_address_update() -> laravel::Result<()> {
    db::default_connection()?.before_executing(|query| {
        if query.sql.to_ascii_lowercase().starts_with("update \"users\"") && query.sql.contains("shipping_address") {
            return Err(laravel::Error::msg("Profile update refused"));
        }
        Ok(())
    });
    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_failed_profile_update_keeps_the_mollie_payment(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    germany().await?;
    let customer = customer_with_cart(&app, &mug_on_sale(1990).await?).await?;
    let http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/v2/payments", mollie_payment("tr_kept", "open", "24.80"))
        .with(
            "api.mollie.com/v2/payments/tr_kept",
            mollie_payment("tr_kept", "paid", "24.80"),
        );
    refuse_profile_address_update()?;

    let placed = app
        .post("/checkout")
        .acting_as(&customer)
        .header("x-inertia", "true")
        .json(json!({ "shipping_address": address("DE"), "remember_shipping_address": true }))
        .await;

    http.assert_sent_count(1);
    app.assert_database_count("orders", 1).await;
    app.assert_database_count("payments", 1).await;
    let order = only_order().await?;
    assert_eq!(order.status, OrderStatus::Pending);
    assert_eq!(Cart::find_or_fail(order.cart_id).await?.status, CartStatus::CheckedOut);
    assert!(User::find_or_fail(customer.id).await?.shipping_address.is_none());
    placed
        .assert_status(409)
        .assert_header("x-inertia-location", "https://www.mollie.com/checkout/tr_kept");

    let confirmation = app
        .get(format!("/order-confirmation?orderId={}", order.id))
        .acting_as(&customer)
        .with_cookies_from(&placed)
        .await;
    confirmation
        .assert_inertia()
        .component("Shop/OrderConfirmation")
        .equals("order.order_id", order.id)
        .flash("remember_address_failed", true);
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.method() == Method::POST)
            .count(),
        1
    );
    app.get("/orders")
        .acting_as(&customer)
        .with_cookies_from(&confirmation)
        .await
        .assert_inertia()
        .missing_flash("remember_address_failed");

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_failed_profile_update_keeps_the_free_order_confirmation(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    let http = client::fake().prevent_stray_requests();
    germany().await?;
    let customer = customer_with_cart(&app, &mug_on_sale(1990).await?).await?;
    create!(Promotion::factory() {
        coupon_code: "GRATIS",
        discount_type: DiscountType::Percentage,
        discount_value: Decimal::from(100),
    })
    .await?;
    app.post("/cart/promotion")
        .acting_as(&customer)
        .form([("promotion_code", "GRATIS")])
        .await
        .assert_redirect();
    refuse_profile_address_update()?;

    let placed = app
        .post("/checkout")
        .acting_as(&customer)
        .header("x-inertia", "true")
        .json(json!({ "shipping_address": address("DE"), "remember_shipping_address": true }))
        .await;

    app.assert_database_count("orders", 1).await;
    app.assert_database_count("payments", 0).await;
    let order = only_order().await?;
    assert_eq!((order.status, order.total_cents), (OrderStatus::Paid, 0));
    assert_eq!(Cart::find_or_fail(order.cart_id).await?.status, CartStatus::CheckedOut);
    assert!(User::find_or_fail(customer.id).await?.shipping_address.is_none());
    let url = format!("/order-confirmation?orderId={}", order.id);
    placed.assert_redirect_to(&url);
    app.get(&url)
        .acting_as(&customer)
        .with_cookies_from(&placed)
        .await
        .assert_inertia()
        .component("Shop/OrderConfirmation")
        .equals("order.order_id", order.id)
        .flash("remember_address_failed", true);
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn a_customer_keeps_the_address_in_the_profile(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    germany().await?;
    let customer = customer_with_cart(&app, &mug_on_sale(1990).await?).await?;
    let _http = client::fake()
        .prevent_stray_requests()
        .with("api.mollie.com/v2/payments", mollie_payment("tr_kept", "open", "24.80"));

    app.post("/checkout")
        .acting_as(&customer)
        .json(json!({
            "shipping_address": address("DE"),
            "billing_address": address("DE"),
            "remember_shipping_address": true,
            "remember_billing_address": true,
        }))
        .await
        .assert_redirect();

    let order = only_order().await?;
    assert_eq!(order.user_id, Some(customer.id));
    let customer = User::find_or_fail(customer.id).await?;
    let kept = customer.shipping_address.map(|address| address.0);
    assert_eq!(kept.and_then(|address| address.city), Some("München".to_owned()));
    assert!(customer.billing_address.is_some());
    assert!(customer.has_separate_billing_address);
    assert_eq!(OrderItem::query().count().await?, 1);

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn only_selected_addresses_replace_the_customers_saved_addresses(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _mail = mail::fake();
    germany().await?;
    let variant = mug_on_sale(1990).await?;
    let mut billing = address("DE");
    billing["city"] = json!("Hamburg");

    for (shipping_checked, billing_checked, expected_shipping, expected_billing) in [
        (false, false, "Berlin", "Bonn"),
        (true, false, "München", "Bonn"),
        (false, true, "Berlin", "Hamburg"),
    ] {
        let customer = customer_with_cart(&app, &variant).await?;
        app.put("/profile")
            .acting_as(&customer)
            .json(json!({
                "shipping_address": { "city": "Berlin" },
                "has_separate_billing_address": true,
                "billing_address": { "city": "Bonn" },
            }))
            .await
            .assert_redirect();
        let customer = User::find_or_fail(customer.id).await?;
        let payment_id = format!("tr_{}", customer.id);
        let _http = client::fake().prevent_stray_requests().with(
            "api.mollie.com/v2/payments",
            mollie_payment(&payment_id, "open", "24.80"),
        );

        let placed = app
            .post("/checkout")
            .acting_as(&customer)
            .json(json!({
                "shipping_address": address("DE"),
                "billing_address": billing,
                "remember_shipping_address": shipping_checked,
                "remember_billing_address": billing_checked,
            }))
            .await;
        placed.assert_redirect_to(format!("https://www.mollie.com/checkout/{payment_id}"));
        app.get("/profile")
            .acting_as(&User::find_or_fail(customer.id).await?)
            .with_cookies_from(&placed)
            .await
            .assert_inertia()
            .equals("profile.shipping_address.city", expected_shipping)
            .equals("profile.billing_address.city", expected_billing)
            .equals("profile.has_separate_billing_address", true)
            .missing_flash("remember_address_failed");
    }

    Ok(())
}

#[laravel::test]
async fn a_country_read_failure_leaves_checkout_and_profile_editable(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let customer = customer_with_cart(&app, &mug_on_sale(1990).await?).await?;
    let attempts = std::sync::atomic::AtomicUsize::new(0);
    db::default_connection()?.before_executing(move |query| {
        if query.sql.contains("from \"countries\"") && attempts.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 2 {
            return Err(laravel::Error::msg("Country list unavailable"));
        }
        Ok(())
    });
    for path in ["/checkout", "/profile"] {
        app.get(path)
            .acting_as(&customer)
            .await
            .assert_inertia()
            .equals("countries", json!(null));
    }
    app.get("/api/countries").await.assert_ok().assert_json_count(8);
    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn checkout_requires_a_destination_and_recovers_when_one_returns(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let http = client::fake().prevent_stray_requests().with(
        "api.mollie.com/v2/payments",
        mollie_payment("tr_recovered", "open", "24.80"),
    );
    let customer = customer_with_cart(&app, &mug_on_sale(1990).await?).await?;
    Country::query().delete().await?;
    for path in ["/checkout", "/profile"] {
        app.get(path)
            .acting_as(&customer)
            .await
            .assert_inertia()
            .has_count("countries", 0);
    }
    app.get("/api/countries").await.assert_ok().assert_json_count(0);
    app.post("/checkout")
        .acting_as(&customer)
        .json(checkout_body())
        .await
        .assert_invalid(&["shipping_address.country"]);
    app.assert_database_count("orders", 0).await;
    http.assert_nothing_sent();

    create!(Country::factory() { name: "Germany", code: "DE" }).await?;
    app.get("/api/countries").await.assert_ok().assert_json_count(1);
    app.post("/checkout")
        .acting_as(&customer)
        .json(checkout_body())
        .await
        .assert_redirect_to("https://www.mollie.com/checkout/tr_recovered");
    app.assert_database_count("orders", 1).await;
    Ok(())
}
