use app::models::{
    ArticleCategory, Cart, CartItem, Mug, MugVariant, Price, PrintImage, Promotion, PromotionRedemption,
    PromotionReservation, Prompt, SpodAppearance, SpodArticle, SpodVariant, User,
};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

async fn mug_variant_on_sale(price_cents: i32) -> laravel::Result<MugVariant> {
    let price = create!(Price::factory() { sales_total_input_cents: price_cents }).await?;
    let mug = create!(Mug::factory().complete() { active: true, price_id: price.id }).await?;

    create!(MugVariant::factory() { mug: &mug, name: "White" }).await
}

fn line(variant: &MugVariant) -> [(&'static str, String); 4] {
    [
        ("article_type", "MUG".to_owned()),
        ("article_id", variant.mug_id.to_string()),
        ("variant_id", variant.id.to_string()),
        ("quantity", "2".to_owned()),
    ]
}

async fn guest_with_a_line(app: &Application, variant: &MugVariant) -> TestResponse {
    app.post("/cart/items")
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form(line(variant))
        .await
}

async fn only_item() -> laravel::Result<CartItem> {
    CartItem::query().first().await?.ok_or_else(|| laravel::abort(404))
}

#[laravel::test]
async fn a_guest_adds_a_designed_article_at_todays_price(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(1990).await?;

    let added = guest_with_a_line(&app, &variant).await;

    added.assert_redirect_to("/cart").assert_cookie_present("voenix_guest");
    let item = only_item().await?;
    assert_eq!(
        (item.mug_variant_id, item.quantity, item.price_cents),
        (Some(variant.id), 2, 1990)
    );
    let image = PrintImage::find_or_fail(item.print_image_id).await?;
    assert!(image.guest_token.is_some() && image.user_id.is_none());
    disk.assert_exists(&image.path()).await;

    app.get("/cart")
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .component("Shop/Cart")
        .equals("cart_items_count", 2)
        .equals("cart.subtotal", 3980)
        .equals("cart.total", 3980)
        .equals("cart.total_items", 2)
        .first("cart.items", |line| {
            line.equals("article_type", "MUG")
                .equals("article_id", variant.mug_id)
                .equals("variant_name", "White")
                .equals("price", 1990)
                .equals("available", true)
                .equals("image_id", image.id)
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn a_cart_belongs_to_whoever_filled_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let customer = User::factory().create().await?;
    let variant = mug_variant_on_sale(1990).await?;

    let added = app
        .post("/cart/items")
        .acting_as(&customer)
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form(line(&variant))
        .await;
    added.assert_redirect_to("/cart");

    let cart = Cart::query().first().await?.ok_or_else(|| laravel::abort(404))?;
    assert_eq!((cart.user_id, cart.guest_token), (Some(customer.id), None));
    app.get("/cart")
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .equals("cart.id", json!(null))
        .has_count("cart.items", 0);
    let image = PrintImage::find_or_fail(only_item().await?.print_image_id).await?;
    app.get(format!("/print-images/400/{}", image.id))
        .with_cookies_from(&added)
        .await
        .assert_not_found();
    app.get(format!("/print-images/400/{}", image.id))
        .acting_as(&customer)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn only_what_can_be_bought_goes_into_the_cart(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(1990).await?;
    let other_mug = mug_variant_on_sale(990).await?;
    let inactive = create!(MugVariant::factory() { mug_id: variant.mug_id, active: false }).await?;
    let unpriced = MugVariant::factory().create().await?;
    let hidden_prompt = create!(Prompt::factory() { active: false }).await?;

    for refused in [&inactive, &unpriced] {
        guest_with_a_line(&app, refused).await.assert_invalid(&["variant_id"]);
    }
    app.post("/cart/items")
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form([
            ("article_type", "MUG".to_owned()),
            ("article_id", other_mug.mug_id.to_string()),
            ("variant_id", variant.id.to_string()),
            ("quantity", "1".to_owned()),
        ])
        .await
        .assert_invalid(&["variant_id"]);
    app.post("/cart/items")
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form([
            ("article_type", "MUG".to_owned()),
            ("article_id", variant.mug_id.to_string()),
            ("variant_id", variant.id.to_string()),
            ("quantity", "1".to_owned()),
            ("prompt_id", hidden_prompt.id.to_string()),
        ])
        .await
        .assert_invalid(&["prompt_id"]);
    app.post("/cart/items")
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form([
            ("article_type", "MUG".to_owned()),
            ("article_id", variant.mug_id.to_string()),
            ("variant_id", variant.id.to_string()),
            ("quantity", "100".to_owned()),
        ])
        .await
        .assert_invalid(&["quantity"]);
    app.post("/cart/items")
        .form(line(&variant))
        .await
        .assert_invalid(&["image"]);

    app.assert_database_count("carts", 0).await;
    app.assert_database_count("print_images", 0).await;
    let files: Vec<String> = disk.files(PrintImage::FOLDER).try_collect().await?;
    assert!(files.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_quantity_change_takes_todays_price(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(1990).await?;
    let added = guest_with_a_line(&app, &variant).await;
    let item = only_item().await?;
    let mug = Mug::find_or_fail(variant.mug_id).await?;
    update!(Price::query().filter(Price::id.eq(mug.price_id.unwrap_or_default())) {
        sales_total_input_cents: 2490,
    })
    .await?;

    app.patch(format!("/cart/items/{}", item.id))
        .with_cookies_from(&added)
        .form([("quantity", "3")])
        .await
        .assert_redirect();

    let item = only_item().await?;
    assert_eq!((item.quantity, item.price_cents), (3, 2490));

    update!(MugVariant::query().filter(MugVariant::id.eq(variant.id)) { active: false }).await?;
    app.patch(format!("/cart/items/{}", item.id))
        .with_cookies_from(&added)
        .form([("quantity", "5")])
        .await
        .assert_invalid(&["quantity"]);
    assert_eq!(only_item().await?.quantity, 3);

    Ok(())
}

#[laravel::test]
async fn nobody_changes_somebody_elses_cart(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(1990).await?;
    let added = guest_with_a_line(&app, &variant).await;
    let item = only_item().await?;

    app.patch(format!("/cart/items/{}", item.id))
        .form([("quantity", "3")])
        .await
        .assert_not_found();
    app.delete(format!("/cart/items/{}", item.id)).await.assert_not_found();
    app.get(format!("/print-images/400/{}", item.print_image_id))
        .await
        .assert_not_found();
    app.assert_model_exists(&item).await;

    app.delete(format!("/cart/items/{}", item.id))
        .with_cookies_from(&added)
        .await
        .assert_redirect();
    app.assert_model_missing(&item).await;

    Ok(())
}

#[laravel::test]
async fn a_customer_empties_only_their_own_cart(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(1990).await?;
    let added = guest_with_a_line(&app, &variant).await;
    let other = guest_with_a_line(&app, &variant).await;
    app.post("/cart/items")
        .with_cookies_from(&added)
        .attach("image", Attachment::fake_image("second.png", 10, 10))
        .form(line(&variant))
        .await
        .assert_redirect();
    app.assert_database_count("cart_items", 3).await;

    app.delete("/cart").with_cookies_from(&added).await.assert_redirect();

    app.get("/cart")
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .has_count("cart.items", 0);
    app.get("/cart")
        .with_cookies_from(&other)
        .await
        .assert_inertia()
        .has_count("cart.items", 1);

    Ok(())
}

#[laravel::test]
async fn a_promotion_code_discounts_the_cart(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(2000).await?;
    let added = guest_with_a_line(&app, &variant).await;
    let promotion = create!(Promotion::factory() { coupon_code: "Summer", discount_value: Decimal::from(10) }).await?;

    app.post("/cart/promotion")
        .with_cookies_from(&added)
        .form([("promotion_code", " SUMMER ")])
        .await
        .assert_redirect();

    app.get("/cart")
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .equals("cart.subtotal", 4000)
        .equals("cart.discount_amount", 400)
        .equals("cart.total", 3600)
        .equals("cart.applied_promotion.id", promotion.id)
        .equals("cart.applied_promotion.promotion_code", "Summer");

    app.delete("/cart/promotion")
        .with_cookies_from(&added)
        .await
        .assert_redirect();
    let cart = Cart::query().first().await?.ok_or_else(|| laravel::abort(404))?;
    assert_eq!(cart.promotion_id, None);

    Ok(())
}

#[laravel::test]
async fn removing_the_code_frees_the_hold_an_abandoned_checkout_left(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(2000).await?;
    let added = guest_with_a_line(&app, &variant).await;
    let promotion = create!(Promotion::factory() { coupon_code: "ONCE", usage_limit_total: 1 }).await?;
    app.post("/cart/promotion")
        .with_cookies_from(&added)
        .form([("promotion_code", "ONCE")])
        .await
        .assert_redirect();
    let cart = Cart::query().first().await?.ok_or_else(|| laravel::abort(404))?;
    create!(PromotionReservation {
        promotion_id: promotion.id,
        cart_id: cart.id,
        user_id: None,
        created_at: laravel::now(),
    })
    .await?;

    app.delete("/cart/promotion")
        .with_cookies_from(&added)
        .await
        .assert_redirect();

    assert_eq!(PromotionReservation::query().count().await?, 0);

    Ok(())
}

// The Inertia error page would replace the cart, so the coupon form catches it and keeps the cart...
#[laravel::test]
async fn guessing_codes_is_throttled_with_the_error_page(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(2000).await?;
    let added = guest_with_a_line(&app, &variant).await;
    for _ in 0..20 {
        app.post("/cart/promotion")
            .with_cookies_from(&added)
            .form([("promotion_code", "GUESS")])
            .await
            .assert_invalid(&["promotion_code"]);
    }

    app.post("/cart/promotion")
        .with_cookies_from(&added)
        .form([("promotion_code", "GUESS")])
        .await
        .assert_status(429)
        .assert_inertia()
        .component("Error");

    Ok(())
}

#[laravel::test]
async fn a_refused_code_says_why(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let variant = mug_variant_on_sale(2000).await?;
    let added = guest_with_a_line(&app, &variant).await;
    create!(Promotion::factory() { coupon_code: "OFF", is_active: false }).await?;
    create!(Promotion::factory() { coupon_code: "LATER", starts_at: laravel::now() + 1.day() }).await?;
    create!(Promotion::factory() { coupon_code: "GONE", ends_at: laravel::now() - 1.day() }).await?;
    create!(Promotion::factory() { coupon_code: "MINE", usage_limit_per_user: 1 }).await?;
    let used_up = create!(Promotion::factory() { coupon_code: "USED", usage_limit_total: 1 }).await?;
    create!(PromotionRedemption::factory() { promotion: &used_up }).await?;

    for (code, reason) in [
        ("NOPE", "PROMOTION_INVALID_CODE"),
        ("OFF", "PROMOTION_INACTIVE"),
        ("LATER", "PROMOTION_NOT_STARTED"),
        ("GONE", "PROMOTION_EXPIRED"),
        ("MINE", "PROMOTION_LOGIN_REQUIRED"),
        ("USED", "PROMOTION_TOTAL_EXHAUSTED"),
    ] {
        app.post("/cart/promotion")
            .with_cookies_from(&added)
            .form([("promotion_code", code)])
            .await
            .assert_invalid_messages(&[("promotion_code", reason)]);
    }
    let cart = Cart::query().first().await?.ok_or_else(|| laravel::abort(404))?;
    assert_eq!(cart.promotion_id, None);

    Ok(())
}

#[laravel::test]
async fn a_customer_uses_a_personal_allowance_once(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let customer = User::factory().create().await?;
    let variant = mug_variant_on_sale(2000).await?;
    let promotion = create!(Promotion::factory() { coupon_code: "ONCE", usage_limit_per_user: 1 }).await?;
    app.post("/cart/items")
        .acting_as(&customer)
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form(line(&variant))
        .await
        .assert_redirect();

    app.post("/cart/promotion")
        .acting_as(&customer)
        .form([("promotion_code", "ONCE")])
        .await
        .assert_redirect()
        .assert_valid(&["promotion_code"]);

    create!(PromotionRedemption::factory() { promotion: &promotion, user_id: customer.id }).await?;
    app.post("/cart/promotion")
        .acting_as(&customer)
        .form([("promotion_code", "ONCE")])
        .await
        .assert_invalid_messages(&[("promotion_code", "PROMOTION_PER_USER_EXHAUSTED")]);

    Ok(())
}

#[laravel::test]
async fn a_spod_variant_goes_into_the_cart_by_its_own_ids(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let price = create!(Price::factory() { sales_total_input_cents: 2490 }).await?;
    let article = create!(SpodArticle::factory().measured() {
        active: true,
        article_category: ArticleCategory::factory(),
        price_id: price.id,
    })
    .await?;
    let black = create!(SpodAppearance::factory() { spod_article: &article, color_name: "Black" }).await?;
    let variant =
        create!(SpodVariant::factory() { spod_article: &article, spod_appearance: &black, size_label: "M" }).await?;

    let added = app
        .post("/cart/items")
        .attach("image", Attachment::fake_image("design.png", 10, 10))
        .form([
            ("article_type", "SPOD".to_owned()),
            ("article_id", article.id.to_string()),
            ("variant_id", variant.id.to_string()),
            ("quantity", "1".to_owned()),
        ])
        .await;

    added.assert_redirect_to("/cart");
    assert_eq!(only_item().await?.spod_variant_id, Some(variant.id));
    app.get("/cart")
        .with_cookies_from(&added)
        .await
        .assert_inertia()
        .equals("cart.items.0.article_type", "SPOD")
        .equals("cart.items.0.variant_name", "Black / M")
        .equals("cart.items.0.outside_color_code", json!(null))
        .equals("cart.total", 2490);

    Ok(())
}
