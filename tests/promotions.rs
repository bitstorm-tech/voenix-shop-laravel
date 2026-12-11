use app::models::{DiscountType, Order, Promotion, PromotionRedemption, User};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

fn summer() -> serde_json::Value {
    summer_with(json!({}))
}

fn summer_with(changes: serde_json::Value) -> serde_json::Value {
    let mut promotion =
        json!({ "name": "Summer", "coupon_code": "SUMMER10", "discount_type": "PERCENTAGE", "discount_value": 10 });
    promotion
        .as_object_mut()
        .unwrap()
        .extend(changes.as_object().unwrap().clone());
    promotion
}

#[laravel::test]
async fn only_administrators_manage_promotions(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let promotion = Promotion::factory().create().await?;

    app.get("/admin/promotions")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/admin/promotions")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/promotions")
        .acting_as(&customer)
        .json(summer())
        .await
        .assert_forbidden();
    app.put(format!("/admin/promotions/{}", promotion.id))
        .acting_as(&customer)
        .json(summer())
        .await
        .assert_forbidden();
    app.delete(format!("/admin/promotions/{}", promotion.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("promotions", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_the_promotions_by_name_with_their_redemptions(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let winter = create!(Promotion::factory() { name: "Winter" }).await?;
    create!(Promotion::factory() { name: "Autumn" }).await?;
    create!(PromotionRedemption::factory() { promotion_id: winter.id }).await?;

    app.get("/admin/promotions")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Promotions/Index")
        .has_count("promotions", 2)
        .equals("promotions.0.name", "Autumn")
        .equals("promotions.0.redemptions_count", 0)
        .equals("promotions.1.name", "Winter")
        .equals("promotions.1.redemptions_count", 1);

    Ok(())
}

#[laravel::test]
async fn an_administrator_adds_a_promotion(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/promotions")
        .acting_as(&admin)
        .json(json!({
            "name": " Summer ",
            "coupon_code": " Summer10 ",
            "discount_type": "FIXED_AMOUNT",
            "discount_value": 500,
            "starts_at": "2026-06-01T00:00:00.000Z",
            "ends_at": "2026-08-31T22:00:00+02:00",
            "usage_limit_total": 100,
            "usage_limit_per_user": 1,
            "is_active": true,
        }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Promotions/Index")
        .flash("toast", "Summer was created.")
        .has_count("promotions", 1);

    let promotion = Promotion::query().first_or_fail().await?;
    assert_eq!(promotion.name, "Summer");
    assert_eq!(promotion.coupon_code, "Summer10");
    assert_eq!(promotion.discount_type, DiscountType::FixedAmount);
    assert_eq!(promotion.discount_value, Decimal::from(500));
    assert_eq!(promotion.starts_at, Some("2026-06-01T00:00:00Z".parse()?));
    assert_eq!(promotion.ends_at, Some("2026-08-31T20:00:00Z".parse()?));
    assert_eq!(promotion.usage_limit_total, Some(100));
    assert_eq!(promotion.usage_limit_per_user, Some(1));
    assert!(promotion.is_active);

    Ok(())
}

#[laravel::test]
async fn a_promotion_without_options_is_unscheduled_unlimited_and_inactive(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/promotions")
        .acting_as(&admin)
        .json(summer())
        .await
        .assert_redirect_to("/admin/promotions");

    app.assert_database_has(
        "promotions",
        json!({
            "coupon_code": "SUMMER10",
            "starts_at": null,
            "ends_at": null,
            "usage_limit_total": null,
            "usage_limit_per_user": null,
            "is_active": false,
        }),
    )
    .await;

    app.post("/admin/promotions")
        .acting_as(&admin)
        .json(summer_with(
            json!({ "coupon_code": "OPEN_END", "ends_at": "2026-08-31T00:00:00Z" }),
        ))
        .await
        .assert_redirect_to("/admin/promotions");

    Ok(())
}

#[laravel::test]
async fn promotion_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/promotions")
        .acting_as(&admin)
        .json(json!({ "name": " ", "coupon_code": "", "discount_type": "HALF", "discount_value": null }))
        .await
        .assert_invalid(&["name", "coupon_code", "discount_type", "discount_value"]);

    app.post("/admin/promotions")
        .acting_as(&admin)
        .json(json!({
            "name": "x".repeat(256),
            "coupon_code": "x".repeat(65),
            "discount_type": "PERCENTAGE",
            "discount_value": 0,
            "usage_limit_total": 0,
            "usage_limit_per_user": -1,
        }))
        .await
        .assert_invalid(&[
            "name",
            "coupon_code",
            "discount_value",
            "usage_limit_total",
            "usage_limit_per_user",
        ]);

    app.post("/admin/promotions")
        .acting_as(&admin)
        .json(summer_with(
            json!({ "starts_at": "2026-06-02T00:00:00Z", "ends_at": "2026-06-01T00:00:00Z" }),
        ))
        .await
        .assert_invalid(&["ends_at"]);

    for (discount_type, discount_value) in [("PERCENTAGE", 100.01), ("PERCENTAGE", 10.005), ("FIXED_AMOUNT", 5.5)] {
        app.post("/admin/promotions")
            .acting_as(&admin)
            .json(summer_with(
                json!({ "discount_type": discount_type, "discount_value": discount_value }),
            ))
            .await
            .assert_invalid(&["discount_value"]);
    }

    app.assert_database_empty("promotions").await;

    Ok(())
}

#[laravel::test]
async fn a_coupon_code_is_taken_once_regardless_of_case(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Promotion::factory() { coupon_code: "SUMMER10" }).await?;
    let winter = create!(Promotion::factory() { coupon_code: "WINTER" }).await?;

    app.post("/admin/promotions")
        .acting_as(&admin)
        .json(summer_with(json!({ "coupon_code": "summer10" })))
        .await
        .assert_invalid(&["coupon_code"]);

    app.put(format!("/admin/promotions/{}", winter.id))
        .acting_as(&admin)
        .json(summer())
        .await
        .assert_invalid(&["coupon_code"]);

    app.assert_database_count("promotions", 2).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_reconfigures_an_unredeemed_promotion(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let promotion = create!(Promotion::factory() { name: "Old" }).await?;

    app.put(format!("/admin/promotions/{}", promotion.id))
        .acting_as(&admin)
        .json(summer_with(json!({ "discount_value": 12.5, "is_active": true })))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Summer was saved.");

    app.assert_database_has(
        "promotions",
        json!({ "id": promotion.id, "name": "Summer", "coupon_code": "SUMMER10", "is_active": true }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_redeemed_promotion_only_switches_its_active_state(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let promotion = create!(Promotion::factory() {
        name: "Summer",
        coupon_code: "SUMMER10",
        discount_value: Decimal::from(10),
        starts_at: "2026-06-01T00:00:00Z".parse::<laravel::time::Timestamp>()?,
        is_active: true,
    })
    .await?;
    create!(PromotionRedemption::factory() { promotion_id: promotion.id }).await?;

    app.put(format!("/admin/promotions/{}", promotion.id))
        .acting_as(&admin)
        .json(summer_with(
            json!({ "discount_value": 20, "starts_at": "2026-06-01T00:00:00Z" }),
        ))
        .await
        .assert_invalid(&["promotion"]);

    app.put(format!("/admin/promotions/{}", promotion.id))
        .acting_as(&admin)
        .json(summer_with(json!({
            "discount_value": "10.00",
            "starts_at": "2026-06-01T02:00:00+02:00",
            "is_active": false,
        })))
        .await
        .assert_redirect_to("/admin/promotions");

    app.assert_database_has(
        "promotions",
        json!({ "id": promotion.id, "discount_value": "10.00", "is_active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_deletes_an_unredeemed_promotion(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let promotion = create!(Promotion::factory() { name: "Summer" }).await?;
    let redeemed = create!(Promotion::factory() { name: "Winter" }).await?;
    create!(PromotionRedemption::factory() { promotion_id: redeemed.id }).await?;

    app.delete(format!("/admin/promotions/{}", promotion.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Summer was deleted.")
        .has_count("promotions", 1);

    app.delete(format!("/admin/promotions/{}", redeemed.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["promotion"]);

    app.assert_database_has("promotions", json!({ "id": redeemed.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_promotion_an_order_names_is_not_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let promotion = Promotion::factory().create().await?;
    create!(Order::factory() { promotion_id: promotion.id }).await?;

    app.delete(format!("/admin/promotions/{}", promotion.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["promotion"]);

    app.assert_database_has("promotions", json!({ "id": promotion.id }))
        .await;

    Ok(())
}
