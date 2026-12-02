use app::models::{Country, Supplier, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn acme() -> serde_json::Value {
    json!({ "name": "Acme" })
}

#[laravel::test]
async fn only_administrators_manage_suppliers(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let supplier = Supplier::factory().create().await?;

    app.get("/admin/suppliers")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.post("/admin/suppliers").json(acme()).await.assert_unauthorized();

    app.get("/admin/suppliers")
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/admin/suppliers")
        .acting_as(&customer)
        .json(acme())
        .await
        .assert_forbidden();
    app.put(format!("/admin/suppliers/{}", supplier.id))
        .acting_as(&customer)
        .json(acme())
        .await
        .assert_forbidden();
    app.delete(format!("/admin/suppliers/{}", supplier.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("suppliers", 1).await;
    app.assert_database_has("suppliers", json!({ "id": supplier.id, "name": supplier.name }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_the_suppliers_by_name_with_their_country(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let germany = create!(Country::factory() { name: "Germany", code: "DE" }).await?;
    create!(Supplier::factory() { name: "Zeta" }).await?;
    create!(Supplier::factory() { name: "Acme", country_id: germany.id }).await?;

    app.get("/admin/suppliers")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Suppliers/Index")
        .has_count("suppliers", 2)
        .equals("suppliers.0.name", "Acme")
        .equals("suppliers.0.country.code", "DE")
        .equals("suppliers.1.name", "Zeta")
        .equals("suppliers.1.country", serde_json::Value::Null)
        .has_count("countries", 1)
        .equals("countries.0.id", germany.id);

    Ok(())
}

#[laravel::test]
async fn an_administrator_adds_a_supplier(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let germany = create!(Country::factory() { name: "Germany", code: "DE" }).await?;

    app.post("/admin/suppliers")
        .acting_as(&admin)
        .json(json!({
            "name": " Acme ",
            "first_name": " ",
            "city": " Berlin ",
            "country_id": germany.id,
            "email": " info@example.test ",
        }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Suppliers/Index")
        .flash("toast", "Acme was created.")
        .has_count("suppliers", 1);

    app.assert_database_has(
        "suppliers",
        json!({
            "name": "Acme",
            "first_name": null,
            "city": "Berlin",
            "country_id": germany.id,
            "email": "info@example.test",
            "website": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn supplier_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let too_long = "x".repeat(256);

    app.post("/admin/suppliers")
        .acting_as(&admin)
        .json(json!({ "name": " ", "postal_code": "1".repeat(21), "country_id": 999, "email": "ada@" }))
        .await
        .assert_invalid(&["name", "postal_code", "country_id", "email"]);

    app.post("/admin/suppliers")
        .acting_as(&admin)
        .json(json!({ "name": too_long, "title": too_long, "phone_number3": too_long, "website": too_long }))
        .await
        .assert_invalid(&["name", "title", "phone_number3", "website"]);

    app.assert_database_empty("suppliers").await;

    Ok(())
}

#[laravel::test]
async fn saving_a_supplier_replaces_every_field(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = create!(Supplier::factory() { name: "Acme", city: "Berlin", email: "info@acme.test" }).await?;

    app.put(format!("/admin/suppliers/{}", supplier.id))
        .acting_as(&admin)
        .json(json!({ "name": "Acme GmbH", "street": "Hauptstraße" }))
        .await
        .assert_redirect_to("/admin/suppliers");

    app.assert_database_has(
        "suppliers",
        json!({ "id": supplier.id, "name": "Acme GmbH", "street": "Hauptstraße", "city": null, "email": null }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_deletes_a_supplier(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = create!(Supplier::factory() { name: "Acme" }).await?;

    app.delete(format!("/admin/suppliers/{}", supplier.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Acme was deleted.")
        .has_count("suppliers", 0);

    app.delete(format!("/admin/suppliers/{}", supplier.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn closing_a_country_keeps_its_suppliers(app: Application) -> laravel::Result<()> {
    let germany = Country::factory().create().await?;
    let supplier = create!(Supplier::factory() { country_id: germany.id }).await?;

    germany.delete().await?;

    app.assert_database_has("suppliers", json!({ "id": supplier.id, "country_id": null }))
        .await;

    Ok(())
}
