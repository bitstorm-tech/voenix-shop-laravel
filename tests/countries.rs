use app::models::{Country, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn migrated(code: &str) -> laravel::Result<Country> {
    Ok(Country::shipping_to(code)
        .await?
        .expect("the migration ships to {code}"))
}

fn denmark() -> serde_json::Value {
    json!({ "name": "Denmark", "code": "DK", "shipping_cost_cents": 690, "free_shipping_threshold_cents": null })
}

#[laravel::test]
async fn the_storefront_lists_destinations_by_code_with_dial_codes(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { name: "Nowhere", code: "ZZ" }).await?;

    app.get("/api/countries")
        .await
        .assert_ok()
        .assert_json_count(9)
        .assert_json(json!([
            { "code": "AT", "dial_code": "+43" },
            { "code": "BE" },
            {
                "name": "Germany",
                "code": "DE",
                "dial_code": "+49",
                "shipping_cost_cents": 599,
                "free_shipping_threshold_cents": 5000,
            },
            { "code": "ES" },
            { "code": "FR", "dial_code": "+33" },
            { "code": "IT" },
            { "code": "NL" },
            { "code": "SE" },
            { "code": "ZZ", "dial_code": null },
        ]))
        .assert_json_missing_path("0.id");

    Ok(())
}

#[laravel::test]
async fn a_migrated_database_ships_to_eight_countries(app: Application) -> laravel::Result<()> {
    app.assert_database_count("countries", 8).await;
    for (code, shipping_cost_cents, free_shipping_threshold_cents) in [
        ("DE", 599, 5000),
        ("FR", 799, 10000),
        ("IT", 799, 10000),
        ("ES", 799, 10000),
        ("AT", 699, 7500),
        ("BE", 699, 7500),
        ("NL", 699, 7500),
        ("SE", 699, 7500),
    ] {
        app.assert_database_has(
            "countries",
            json!({ "code": code, "shipping_cost_cents": shipping_cost_cents, "free_shipping_threshold_cents": free_shipping_threshold_cents }),
        )
        .await;
    }

    Ok(())
}

#[laravel::test]
async fn a_destination_is_found_however_its_code_is_spelled(_app: Application) -> laravel::Result<()> {
    let germany = migrated("DE").await?;

    for code in ["DE", "de", " de "] {
        assert_eq!(
            Country::shipping_to(code).await?.map(|country| country.id),
            Some(germany.id)
        );
    }

    for code in ["", "DK", "DEU"] {
        assert!(Country::shipping_to(code).await?.is_none());
    }

    Ok(())
}

#[laravel::test]
async fn only_administrators_manage_countries(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let germany = migrated("DE").await?;

    app.get("/admin/countries")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.post("/admin/countries").json(denmark()).await.assert_unauthorized();

    app.get("/admin/countries")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/countries")
        .acting_as(&customer)
        .json(denmark())
        .await
        .assert_forbidden();
    app.put(format!("/admin/countries/{}", germany.id))
        .acting_as(&customer)
        .json(denmark())
        .await
        .assert_forbidden();
    app.delete(format!("/admin/countries/{}", germany.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("countries", 8).await;
    app.assert_database_has("countries", json!({ "name": "Germany" })).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_the_destinations_by_code(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let germany = migrated("DE").await?;

    app.get("/admin/countries")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Countries/Index")
        .has_count("countries", 8)
        .equals("countries.0.code", "AT")
        .equals("countries.1.code", "BE")
        .scope("countries.2", |country| {
            country
                .equals("id", germany.id)
                .equals("name", "Germany")
                .equals("code", "DE")
                .equals("shipping_cost_cents", 599)
                .equals("free_shipping_threshold_cents", 5000)
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn an_administrator_opens_a_destination(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/countries")
        .acting_as(&admin)
        .json(json!({ "name": " Denmark ", "code": " dk ", "shipping_cost_cents": 690 }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Countries/Index")
        .flash("toast", "Denmark (DK) was created.")
        .has_count("countries", 9);

    app.assert_database_has(
        "countries",
        json!({ "name": "Denmark", "code": "DK", "shipping_cost_cents": 690, "free_shipping_threshold_cents": null }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn country_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/countries")
        .acting_as(&admin)
        .json(json!({ "name": " ", "code": "D1", "shipping_cost_cents": -1, "free_shipping_threshold_cents": 0 }))
        .await
        .assert_invalid(&["name", "code", "shipping_cost_cents", "free_shipping_threshold_cents"]);

    app.post("/admin/countries")
        .acting_as(&admin)
        .json(json!({ "name": "Germany", "code": "DEU", "shipping_cost_cents": null }))
        .await
        .assert_invalid(&["code", "shipping_cost_cents"])
        .assert_valid(&["name"]);

    app.post("/admin/countries")
        .acting_as(&admin)
        .json(json!({ "name": "Germany", "code": "DE", "shipping_cost_cents": 3_000_000_000_i64 }))
        .await
        .assert_invalid(&["shipping_cost_cents"]);

    app.assert_database_count("countries", 8).await;

    Ok(())
}

#[laravel::test]
async fn a_taken_name_or_code_is_invalid(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let germany = migrated("DE").await?;
    let france = migrated("FR").await?;

    app.post("/admin/countries")
        .acting_as(&admin)
        .json(json!({ "name": "GERMANY", "code": "GE", "shipping_cost_cents": 490 }))
        .await
        .assert_invalid(&["name"]);

    app.post("/admin/countries")
        .acting_as(&admin)
        .json(json!({ "name": "Deutschland", "code": "de", "shipping_cost_cents": 490 }))
        .await
        .assert_invalid(&["name"]);

    app.put(format!("/admin/countries/{}", france.id))
        .acting_as(&admin)
        .from("/admin/countries")
        .form([("name", "France"), ("code", "DE"), ("shipping_cost_cents", "490")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    app.assert_database_count("countries", 8).await;
    app.assert_database_has(
        "countries",
        json!({ "id": germany.id, "name": "Germany", "code": "DE" }),
    )
    .await;
    app.assert_database_has("countries", json!({ "id": france.id, "name": "France", "code": "FR" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_changes_and_closes_a_destination(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let germany = migrated("DE").await?;

    app.put(format!("/admin/countries/{}", germany.id))
        .acting_as(&admin)
        .json(json!({ "name": "Germany", "code": "de", "shipping_cost_cents": 0 }))
        .await
        .assert_redirect_to("/admin/countries");

    app.assert_database_has(
        "countries",
        json!({ "id": germany.id, "code": "DE", "shipping_cost_cents": 0, "free_shipping_threshold_cents": null }),
    )
    .await;

    app.delete(format!("/admin/countries/{}", germany.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Germany (DE) was deleted.")
        .has_count("countries", 7);

    assert!(Country::shipping_to("DE").await?.is_none());
    app.delete(format!("/admin/countries/{}", germany.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}
