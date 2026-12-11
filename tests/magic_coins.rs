use app::models::{
    Cart, CartItem, MagicCoinBalance, MagicCoinRequest, MagicCoinRequestBlock, MagicCoinRequestStatus, MailKind, Order,
    OrderStatus, OutboxMail, PostalAddress, User,
};
use app::testing::{outbox, outbox_html};
use laravel::db::Json;
use laravel::http::client::{self, Attachment};
use laravel::model::create;
use laravel::testing::prelude::*;

fn png() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(3, 2, image::Rgba([0, 0, 0, 0]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn app_with_operations_mailbox() -> Application {
    app::testing::configure()
        .with_env("OPERATIONS_ALERT_EMAIL", "ops@example.com, alerts@example.com")
        .create()
}

async fn customer_without_coins() -> laravel::Result<User> {
    let customer = User::factory().create().await?;
    create!(MagicCoinBalance {
        user_id: customer.id,
        balance: 0
    })
    .await?;

    Ok(customer)
}

async fn balance_of(user: &User) -> laravel::Result<Option<i32>> {
    MagicCoinBalance::query()
        .filter(MagicCoinBalance::user_id.eq(user.id))
        .value(MagicCoinBalance::balance)
        .await
}

#[laravel::test(app = app_with_operations_mailbox)]
async fn a_customer_out_of_coins_asks_for_more(app: Application) -> laravel::Result<()> {
    let customer = customer_without_coins().await?;

    app.get("/magic-coin-request")
        .acting_as(&customer)
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_exact_json(json!({ "status": "CAN_REQUEST" }));

    app.post("/magic-coin-request")
        .acting_as(&customer)
        .await
        .assert_created()
        .assert_header("cache-control", "no-store")
        .assert_exact_json(json!({ "status": "PENDING" }));
    app.post("/magic-coin-request")
        .acting_as(&customer)
        .await
        .assert_status(409)
        .assert_exact_json(json!({ "status": "PENDING" }));
    app.get("/magic-coin-request")
        .acting_as(&customer)
        .await
        .assert_exact_json(json!({ "status": "PENDING" }));

    let request = MagicCoinRequest::query().first_or_fail().await?;
    assert_eq!(request.user_id, customer.id);
    assert_eq!(request.status, MagicCoinRequestStatus::Pending);
    let alerts = outbox(MailKind::MagicCoinRequestAlert).await?;
    let recipients: Vec<&str> = alerts.iter().map(|alert| alert.recipients.as_str()).collect();
    assert_eq!(
        recipients,
        ["ops@example.com", "alerts@example.com"],
        "one mail per address"
    );
    let html = outbox_html(&alerts[0]);
    assert!(html.contains(&customer.email) && html.contains("/admin/magic-coin-requests"));

    Ok(())
}

#[laravel::test]
async fn only_a_customer_whose_coins_are_used_up_may_ask(app: Application) -> laravel::Result<()> {
    let newcomer = User::factory().create().await?;
    let spender = User::factory().create().await?;
    create!(MagicCoinBalance {
        user_id: spender.id,
        balance: 1
    })
    .await?;
    let blocked = customer_without_coins().await?;
    create!(MagicCoinRequestBlock { user_id: blocked.id }).await?;

    app.post("/magic-coin-request")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    for customer in [&newcomer, &spender] {
        app.post("/magic-coin-request")
            .acting_as(customer)
            .await
            .assert_status(409)
            .assert_exact_json(json!({ "status": "COINS_AVAILABLE" }));
    }
    app.get("/magic-coin-request")
        .acting_as(&blocked)
        .await
        .assert_exact_json(json!({ "status": "BLOCKED" }));
    app.post("/magic-coin-request")
        .acting_as(&blocked)
        .await
        .assert_forbidden()
        .assert_exact_json(json!({ "status": "BLOCKED" }));

    app.assert_database_count("magic_coin_requests", 0).await;
    assert_eq!(OutboxMail::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_administrators_review_magic_coins(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let request = MagicCoinRequest::factory().create().await?;
    let block = MagicCoinRequestBlock::factory().create().await?;

    app.get("/admin/magic-coin-requests")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post(format!("/admin/magic-coin-requests/{}/approval", request.id))
        .acting_as(&customer)
        .json(json!({ "amount": 10 }))
        .await
        .assert_forbidden();
    app.post(format!("/admin/magic-coin-requests/{}/rejection", request.id))
        .acting_as(&customer)
        .json(json!({ "block_user": true }))
        .await
        .assert_forbidden();
    app.post("/admin/magic-coin-grants")
        .acting_as(&customer)
        .json(json!({ "email": customer.email, "amount": 10 }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/magic-coin-request-blocks/{}", block.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/admin/background-removals")
        .acting_as(&customer)
        .attach("file", Attachment::fake_image("logo.png", 10, 10))
        .await
        .assert_forbidden();

    app.assert_database_has("magic_coin_requests", json!({ "id": request.id, "status": "PENDING" }))
        .await;
    app.assert_database_count("magic_coin_request_blocks", 1).await;
    assert_eq!(balance_of(&customer).await?, None);

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_requests_with_their_signals(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer = customer_without_coins().await?;
    create!(MagicCoinRequest::factory().approved(15) { user: &customer, decided_by_user_id: admin.id }).await?;
    let pending = create!(MagicCoinRequest::factory() { user: &customer }).await?;
    let rejected = MagicCoinRequest::factory().rejected().create().await?;
    create!(MagicCoinRequestBlock {
        user_id: rejected.user_id,
        blocked_by_user_id: admin.id
    })
    .await?;

    app.get("/admin/magic-coin-requests")
        .acting_as(&admin)
        .await
        .assert_header("cache-control", "no-store")
        .assert_inertia()
        .component("Admin/MagicCoins/Index")
        .equals("admin_menu_counts.pending_magic_coin_requests", 1)
        .has_count("pending_requests", 1)
        .equals("pending_requests.0.id", pending.id)
        .equals("pending_requests.0.user_email", customer.email.as_str())
        .equals("pending_requests.0.current_balance", 0)
        .equals("pending_requests.0.total_request_count", 2)
        .equals("pending_requests.0.total_approved_coins", 15)
        .equals("pending_requests.0.is_currently_blocked", false)
        .equals("pending_requests.0.user_name", json!(null))
        .equals("pending_requests.0.paid_order_count", 0)
        .equals("pending_requests.0.active_cart_item_count", 0)
        .has_count("decided_requests", 2)
        .has_count("blocks", 1)
        .equals("blocks.0.user_id", rejected.user_id)
        .equals("blocks.0.current_balance", MagicCoinBalance::INITIAL)
        .equals("blocks.0.blocked_by_email", admin.email.as_str());

    Ok(())
}

#[laravel::test]
async fn a_request_shows_the_shop_activity_and_name_of_the_customer(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer = create!(User::factory() {
        shipping_address: Json(PostalAddress {
            first_name: Some(" Ada ".to_owned()),
            last_name: Some("Lovelace".to_owned()),
            street: None,
            house_number: None,
            postal_code: None,
            city: None,
            country: None,
            phone: None,
        }),
    })
    .await?;
    create!(MagicCoinRequest::factory() { user: &customer }).await?;
    create!(Order::factory() { user_id: customer.id, status: OrderStatus::Paid }).await?;
    create!(Order::factory() { user_id: customer.id }).await?;
    let cart = create!(Cart::factory() { user_id: customer.id, guest_token: None::<String> }).await?;
    create!(CartItem::factory() { cart: &cart, quantity: 2 }).await?;
    create!(CartItem::factory() { cart: &cart, quantity: 1, position: 2 }).await?;
    create!(MagicCoinRequestBlock { user_id: customer.id }).await?;

    app.get("/admin/magic-coin-requests")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("pending_requests.0.user_name", "Ada Lovelace")
        .equals("pending_requests.0.paid_order_count", 1)
        .equals("pending_requests.0.active_cart_item_count", 3)
        .equals("blocks.0.user_name", "Ada Lovelace")
        .equals("blocks.0.paid_order_count", 1);

    Ok(())
}

#[laravel::test]
async fn an_administrator_approves_a_request(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer = customer_without_coins().await?;
    let request = create!(MagicCoinRequest::factory() { user: &customer }).await?;

    for amount in [0, 1001] {
        app.post(format!("/admin/magic-coin-requests/{}/approval", request.id))
            .acting_as(&admin)
            .json(json!({ "amount": amount }))
            .await
            .assert_invalid(&["amount"]);
    }
    app.post(format!("/admin/magic-coin-requests/{}/approval", request.id))
        .acting_as(&admin)
        .json(json!({ "amount": 25 }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/MagicCoins/Index")
        .flash(
            "toast",
            format!("Added 25 Magic Coins to {} (new balance: 25).", customer.email).as_str(),
        )
        .has_count("pending_requests", 0)
        .equals("admin_menu_counts.pending_magic_coin_requests", 0);

    let request = MagicCoinRequest::find_or_fail(request.id).await?;
    assert_eq!(request.status, MagicCoinRequestStatus::Approved);
    assert_eq!(request.granted_coins, Some(25));
    assert_eq!(request.decided_by_user_id, Some(admin.id));
    assert!(request.decided_at.is_some());
    assert_eq!(balance_of(&customer).await?, Some(25));
    let granted = outbox(MailKind::MagicCoinsGranted).await?;
    assert_eq!(granted.len(), 1);
    assert_eq!(granted[0].recipients, customer.email);
    assert!(outbox_html(&granted[0]).contains("/products\""));

    app.post(format!("/admin/magic-coin-requests/{}/approval", request.id))
        .acting_as(&admin)
        .json(json!({ "amount": 25 }))
        .await
        .assert_invalid(&["request"]);
    assert_eq!(balance_of(&customer).await?, Some(25));

    Ok(())
}

#[laravel::test]
async fn an_administrator_rejects_a_request_and_may_block_the_customer(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let gentle = customer_without_coins().await?;
    let pushy = customer_without_coins().await?;
    let first = create!(MagicCoinRequest::factory() { user: &gentle }).await?;
    let second = create!(MagicCoinRequest::factory() { user: &pushy }).await?;

    app.post(format!("/admin/magic-coin-requests/{}/rejection", first.id))
        .acting_as(&admin)
        .json(json!({ "block_user": false }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash(
            "toast",
            format!("{} was rejected without blocking future requests.", gentle.email).as_str(),
        );
    app.post(format!("/admin/magic-coin-requests/{}/rejection", second.id))
        .acting_as(&admin)
        .json(json!({ "block_user": true }))
        .await
        .assert_redirect();

    app.assert_database_has(
        "magic_coin_requests",
        json!({ "id": first.id, "status": "REJECTED", "blocked_user": false, "decided_by_user_id": admin.id }),
    )
    .await;
    app.assert_database_has(
        "magic_coin_requests",
        json!({ "id": second.id, "status": "REJECTED", "blocked_user": true }),
    )
    .await;
    app.assert_database_has(
        "magic_coin_request_blocks",
        json!({ "user_id": pushy.id, "blocked_by_user_id": admin.id }),
    )
    .await;
    app.assert_database_count("magic_coin_request_blocks", 1).await;
    assert_eq!(OutboxMail::query().count().await?, 0);

    app.post("/magic-coin-request")
        .acting_as(&gentle)
        .await
        .assert_created();
    app.post("/magic-coin-request")
        .acting_as(&pushy)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn an_administrator_grants_coins_directly(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let waiting = customer_without_coins().await?;
    let request = create!(MagicCoinRequest::factory() { user: &waiting }).await?;
    let newcomer = User::factory().create().await?;

    app.post("/admin/magic-coin-grants")
        .acting_as(&admin)
        .json(json!({ "email": "nobody@example.com", "amount": 5 }))
        .await
        .assert_invalid(&["email"]);
    app.post("/admin/magic-coin-grants")
        .acting_as(&admin)
        .json(json!({ "email": waiting.email.to_uppercase(), "amount": 5 }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash(
            "toast",
            format!("Added 5 Magic Coins to {} (new balance: 5).", waiting.email).as_str(),
        );
    app.post("/admin/magic-coin-grants")
        .acting_as(&admin)
        .json(json!({ "email": newcomer.email, "amount": 5 }))
        .await
        .assert_redirect();

    assert_eq!(balance_of(&waiting).await?, Some(5));
    assert_eq!(balance_of(&newcomer).await?, Some(MagicCoinBalance::INITIAL + 5));
    app.assert_database_has(
        "magic_coin_requests",
        json!({ "id": request.id, "status": "APPROVED", "granted_coins": 5, "decided_by_user_id": admin.id }),
    )
    .await;
    assert_eq!(outbox(MailKind::MagicCoinsGranted).await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn an_administrator_unblocks_a_customer(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let customer = customer_without_coins().await?;
    let block = create!(MagicCoinRequestBlock { user_id: customer.id }).await?;

    app.delete(format!("/admin/magic-coin-request-blocks/{}", block.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash(
            "toast",
            format!("{} can request Magic Coins again.", customer.email).as_str(),
        )
        .has_count("blocks", 0);

    app.post("/magic-coin-request")
        .acting_as(&customer)
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn the_menu_count_is_shared_with_administrators_only(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    MagicCoinRequest::factory().create().await?;

    app.get("/profile")
        .acting_as(&customer)
        .await
        .assert_inertia()
        .equals("admin_menu_counts", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn an_administrator_removes_an_image_background(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let http = client::fake()
        .with(
            "fal.run/fal-ai/bria/background/remove",
            json!({ "image": { "url": "https://v3.fal.media/files/cut-out.png" } }),
        )
        .with("v3.fal.media/files/cut-out.png", client::response().body(png()))
        .prevent_stray_requests();

    app.post("/admin/background-removals")
        .acting_as(&admin)
        .attach("file", Attachment::fake_image("logo.png", 10, 10))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    http.assert_sent(|request| {
        request.data()["image_url"]
            .as_str()
            .is_some_and(|uri| uri.starts_with("data:image/png;base64,"))
    });
    drop(http);

    let _http = client::fake().with("fal.run/*", 500);
    app.post("/admin/background-removals")
        .acting_as(&admin)
        .attach("file", Attachment::fake_image("logo.png", 10, 10))
        .await
        .assert_status(502);
    app.post("/admin/background-removals")
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("file", Attachment::fake("notes.txt", 1))
        .await
        .assert_invalid(&["file"]);

    Ok(())
}
