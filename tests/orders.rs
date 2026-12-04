use app::models::{
    CartItem, Mug, MugVariant, Order, OrderItem, OrderStatus, Payment, PaymentStatus, Price, PrintImage, User,
};
use app::support::catalog::ArticleType;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;

fn app_with_mollie() -> Application {
    app::testing::configure()
        .with_env("MOLLIE_API_KEY", "test_key")
        .with_env("MOLLIE_WEBHOOK_SECRET", "a-webhook-secret-of-some-length")
        .create()
}

/// A guest's order of one mug, with the guest token that placed it.
async fn guest_order() -> laravel::Result<(Order, String)> {
    let order = Order::factory().create().await?;
    let image = create!(PrintImage::factory() { guest_token: order.guest_token.clone() }).await?;
    create!(OrderItem::factory() { order: &order, print_image: &image, quantity: 2 }).await?;
    let token = order.guest_token.clone().unwrap_or_default();

    Ok((order, token))
}

#[laravel::test]
async fn a_guest_sees_the_orders_of_the_guest_cookie_only(app: Application) -> laravel::Result<()> {
    let (order, token) = guest_order().await?;
    guest_order().await?;
    create!(Payment::factory() { order: &order, status: PaymentStatus::Expired }).await?;

    app.get("/orders")
        .cookie("voenix_guest", &token)
        .await
        .assert_inertia()
        .component("Shop/Orders")
        .has_count("orders", 1)
        .first("orders", |listed| {
            listed
                .equals("order_id", order.id)
                .equals("status", "PENDING")
                .equals("payment_status", "EXPIRED")
                .equals("total", 2480)
                .equals("items.0.quantity", 2)
                .equals("items.0.article_type", "MUG")
                .missing("access_token")
                .etc()
        });
    app.get("/orders").await.assert_inertia().has_count("orders", 0);

    Ok(())
}

#[laravel::test]
async fn the_link_from_the_mail_shows_its_one_order(app: Application) -> laravel::Result<()> {
    let (order, _) = guest_order().await?;

    app.get(format!("/order/{}", order.access_token))
        .await
        .assert_header("referrer-policy", "no-referrer")
        .assert_header("cache-control", "no-store")
        .assert_inertia()
        .component("Shop/OrderLink")
        .equals("order.order_id", order.id);
    app.get(format!("/order/{}", "x".repeat(43)))
        .await
        .assert_inertia()
        .equals("order", json!(null));

    Ok(())
}

#[laravel::test(app = app_with_mollie)]
async fn the_confirmation_asks_mollie_while_the_payment_is_under_way(app: Application) -> laravel::Result<()> {
    let (order, token) = guest_order().await?;
    create!(Payment::factory() { order: &order, mollie_payment_id: "tr_back" }).await?;
    let _http = client::fake().prevent_stray_requests().with(
        "api.mollie.com/v2/payments/tr_back",
        json!({ "id": "tr_back", "status": "paid", "amount": { "currency": "EUR", "value": "24.80" } }),
    );

    app.get(format!("/order-confirmation?orderId={}", order.id))
        .cookie("voenix_guest", &token)
        .await
        .assert_inertia()
        .component("Shop/OrderConfirmation")
        .equals("order.status", "PAID")
        .equals("order.payment_status", "PAID");
    app.get(format!("/order-confirmation?orderId={}", order.id))
        .await
        .assert_inertia()
        .equals("order", json!(null));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);

    Ok(())
}

#[laravel::test]
async fn an_ordered_line_goes_back_into_the_cart_at_todays_price(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let customer = User::factory().create().await?;
    let price = create!(Price::factory() { sales_total_input_cents: 2190 }).await?;
    let mug = create!(Mug::factory().complete() { active: true, price_id: price.id }).await?;
    let variant = create!(MugVariant::factory() { mug: &mug }).await?;
    let order = create!(Order::factory() { user_id: customer.id }).await?;
    let image = create!(PrintImage::factory() { user_id: customer.id }).await?;
    storage::put(&image.path(), b"png".to_vec()).await?;
    let ordered = create!(OrderItem::factory() {
        order: &order,
        print_image: &image,
        article_type: ArticleType::Mug,
        article_id: mug.id,
        variant_id: variant.id,
        price_cents: 1990,
    })
    .await?;

    app.post(format!("/cart/order-items/{}", ordered.id))
        .await
        .assert_not_found();
    app.post(format!("/cart/order-items/{}", ordered.id))
        .acting_as(&customer)
        .await
        .assert_redirect();

    let item = CartItem::query().first().await?.expect("the line is back");
    assert_eq!(
        (
            item.mug_variant_id,
            item.quantity,
            item.price_cents,
            item.print_image_id
        ),
        (Some(variant.id), 1, 2190, image.id)
    );

    app.post(format!("/cart/order-items/{}", ordered.id))
        .acting_as(&customer)
        .await
        .assert_redirect();
    let lines = CartItem::query().get().await?;
    assert_eq!(lines.iter().map(|line| line.quantity).collect::<Vec<_>>(), [2]);
    let mut line = item;
    update!(line {
        quantity: CartItem::MAXIMUM_QUANTITY
    })
    .await?;
    app.post(format!("/cart/order-items/{}", ordered.id))
        .acting_as(&customer)
        .await
        .assert_redirect();
    assert_eq!(
        CartItem::find_or_fail(line.id).await?.quantity,
        CartItem::MAXIMUM_QUANTITY
    );

    disk.delete(&image.path()).await?;
    app.post(format!("/cart/order-items/{}", ordered.id))
        .acting_as(&customer)
        .await
        .assert_invalid_messages(&[("order_item", "CART_IMAGE_UNAVAILABLE")]);

    Ok(())
}
