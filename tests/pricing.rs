use app::models::{Price, User, Vat};
use app::support::pricing;
use laravel::model::create;
use laravel::testing::prelude::*;

fn price(vat: &Vat) -> serde_json::Value {
    json!({
        "purchase_vat_id": vat.id,
        "purchase_calculation_mode": "NET",
        "purchase_active_row": "COST",
        "purchase_price_input_cents": 1000,
        "purchase_cost_input_cents": 250,
        "purchase_cost_percent": 0,
        "sales_vat_id": vat.id,
        "sales_calculation_mode": "GROSS",
        "sales_active_row": "TOTAL",
        "sales_margin_input_cents": 0,
        "sales_margin_percent": 0,
        "sales_total_input_cents": 2975,
        "discount_type": null,
        "discount_value": null,
    })
}

fn with(mut price: serde_json::Value, changes: serde_json::Value) -> serde_json::Value {
    for (field, value) in changes.as_object().unwrap() {
        price[field] = value.clone();
    }
    price
}

#[laravel::test]
async fn only_administrators_calculate_prices(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let vat = Vat::factory().create().await?;

    app.post("/admin/price-calculations")
        .header("accept", "application/json")
        .json(price(&vat))
        .await
        .assert_unauthorized();
    app.post("/admin/price-calculations")
        .acting_as(&customer)
        .json(price(&vat))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn an_administrator_calculates_a_price(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = create!(Vat::factory() { percent: 19 }).await?;

    app.post("/admin/price-calculations")
        .acting_as(&admin)
        .json(with(
            price(&vat),
            json!({
                "purchase_cost_percent": 5,
                "sales_margin_input_cents": 99,
                "discount_type": "PERCENTAGE",
                "discount_value": 10,
            }),
        ))
        .await
        .assert_ok()
        .assert_json(json!({
            "purchase_vat_id": vat.id,
            "purchase_cost_input_cents": 250,
            "purchase_cost_percent": "0",
            "sales_margin_input_cents": 0,
            "sales_total_input_cents": 2975,
            "discount_type": "PERCENTAGE",
            "purchase_price": { "net": 1000, "tax": 190, "gross": 1190 },
            "purchase_cost": { "net": 250, "tax": 48, "gross": 298 },
            "calculated_purchase_cost_percent": "25.00",
            "purchase_total": { "net": 1250, "tax": 238, "gross": 1488 },
            "regular_sales_total": { "net": 2500, "tax": 475, "gross": 2975 },
            "regular_sales_margin": { "net": 1250, "tax": 237, "gross": 1487 },
            "calculated_regular_sales_margin_percent": "99.93",
            "sales_discount": { "net": 250, "tax": 48, "gross": 298 },
            "sales_total": { "net": 2250, "tax": 427, "gross": 2677 },
            "sales_margin": { "net": 999, "tax": 190, "gross": 1189 },
            "calculated_sales_margin_percent": "79.91",
        }));

    app.assert_database_empty("prices").await;

    Ok(())
}

#[laravel::test]
async fn price_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = Vat::factory().create().await?;

    app.post("/admin/price-calculations")
        .acting_as(&admin)
        .json(with(
            price(&vat),
            json!({
                "purchase_vat_id": vat.id + 1,
                "sales_calculation_mode": "BOTH",
                "purchase_price_input_cents": -1,
                "purchase_cost_percent": 10.125,
                "sales_margin_percent": -10000,
                "discount_value": 5,
            }),
        ))
        .await
        .assert_invalid(&[
            "purchase_vat_id",
            "sales_calculation_mode",
            "purchase_price_input_cents",
            "purchase_cost_percent",
            "sales_margin_percent",
            "discount_type",
        ]);

    app.post("/admin/price-calculations")
        .acting_as(&admin)
        .json(with(
            price(&vat),
            json!({ "discount_type": "PERCENTAGE", "discount_value": 100.5 }),
        ))
        .await
        .assert_invalid(&["discount_value"]);

    app.post("/admin/price-calculations")
        .acting_as(&admin)
        .json(with(
            price(&vat),
            json!({ "discount_type": "FIXED_AMOUNT", "discount_value": 1.5 }),
        ))
        .await
        .assert_invalid(&["discount_value"]);

    Ok(())
}

#[laravel::test]
async fn a_price_must_sell_for_something(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = Vat::factory().create().await?;

    app.post("/admin/price-calculations")
        .acting_as(&admin)
        .json(with(
            price(&vat),
            json!({ "sales_active_row": "MARGIN", "sales_margin_input_cents": -1500 }),
        ))
        .await
        .assert_invalid_messages(&[("sales_margin_input_cents", "must not be negative")]);

    app.post("/admin/price-calculations")
        .acting_as(&admin)
        .json(with(
            price(&vat),
            json!({ "discount_type": "FIXED_AMOUNT", "discount_value": 2976 }),
        ))
        .await
        .assert_invalid_messages(&[("discount_value", "must not exceed")]);

    app.post("/admin/price-calculations")
        .acting_as(&admin)
        .json(with(
            price(&vat),
            json!({ "discount_type": "PERCENTAGE", "discount_value": 0.01 }),
        ))
        .await
        .assert_invalid_messages(&[("discount_value", "must reduce")]);

    Ok(())
}

#[laravel::test]
async fn an_inactive_input_is_ignored(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = Vat::factory().create().await?;

    app.post("/admin/price-calculations")
        .acting_as(&admin)
        .json(with(
            price(&vat),
            json!({ "sales_active_row": "MARGIN_PERCENT", "sales_margin_percent": 50 }),
        ))
        .await
        .assert_ok()
        .assert_json(json!({
            "sales_total_input_cents": 0,
            "regular_sales_total": { "gross": 2232 },
        }));

    Ok(())
}

#[laravel::test]
async fn the_default_price_uses_the_default_vat(_app: Application) -> laravel::Result<()> {
    assert!(pricing::default_price().await?.is_none());

    let oldest = create!(Vat::factory() { percent: 7 }).await?;
    let fallback = pricing::default_price().await?.unwrap();
    assert_eq!(fallback.input.purchase_vat_id, oldest.id);

    let standard = create!(Vat::factory() { percent: 19, is_default: true }).await?;
    let price = pricing::default_price().await?.unwrap();
    assert_eq!(price.input.purchase_vat_id, standard.id);
    assert_eq!(price.input.sales_vat_id, standard.id);
    assert_eq!(price.sales_total.gross, 0);

    Ok(())
}

#[laravel::test]
async fn a_vat_entry_used_by_a_price_is_kept(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = create!(Vat::factory() { name: "Reduced" }).await?;
    create!(Price::factory() { purchase_vat: &vat }).await?;

    app.delete(format!("/admin/vat/{}", vat.id))
        .acting_as(&admin)
        .await
        .assert_invalid_messages(&[("vat", "still used by prices")]);

    app.assert_database_has("vats", json!({ "id": vat.id })).await;

    Ok(())
}
