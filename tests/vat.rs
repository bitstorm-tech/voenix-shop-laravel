use app::models::{User, Vat};
use laravel::model::create;
use laravel::testing::prelude::*;

fn reduced() -> serde_json::Value {
    json!({ "name": "Reduced", "percent": 7 })
}

#[laravel::test]
async fn only_administrators_manage_vat(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let vat = Vat::factory().create().await?;

    app.get("/admin/vat")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.post("/admin/vat").json(reduced()).await.assert_unauthorized();

    app.get("/admin/vat").acting_as(&customer).await.assert_redirect_to("/");
    app.post("/admin/vat")
        .acting_as(&customer)
        .json(reduced())
        .await
        .assert_forbidden();
    app.put(format!("/admin/vat/{}", vat.id))
        .acting_as(&customer)
        .json(reduced())
        .await
        .assert_forbidden();
    app.delete(format!("/admin/vat/{}", vat.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("vats", 1).await;
    app.assert_database_has("vats", json!({ "id": vat.id, "name": vat.name }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_the_vat_entries_by_name(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Vat::factory() { name: "Standard", percent: 19, is_default: true }).await?;
    create!(Vat::factory() { name: "Reduced", percent: 7, description: "Food" }).await?;

    app.get("/admin/vat")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Vat/Index")
        .has_count("vats", 2)
        .first("vats", |vat| {
            vat.equals("name", "Reduced")
                .equals("percent", 7)
                .equals("description", "Food")
                .equals("is_default", false)
                .etc()
        })
        .equals("vats.1.name", "Standard")
        .equals("vats.1.is_default", true);

    Ok(())
}

#[laravel::test]
async fn an_administrator_adds_a_vat_entry(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/vat")
        .acting_as(&admin)
        .json(json!({ "name": " Reduced ", "percent": 7, "description": " " }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Vat/Index")
        .flash("toast", "Reduced (7%) was created.")
        .has_count("vats", 1);

    app.assert_database_has(
        "vats",
        json!({ "name": "Reduced", "percent": 7, "description": null, "is_default": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_new_default_replaces_the_previous_one(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let standard = create!(Vat::factory() { name: "Standard", is_default: true }).await?;
    let reduced = create!(Vat::factory() { name: "Reduced", percent: 7 }).await?;

    app.put(format!("/admin/vat/{}", reduced.id))
        .acting_as(&admin)
        .json(json!({ "name": "Reduced", "percent": 7, "description": " Food ", "is_default": true }))
        .await
        .assert_redirect_to("/admin/vat");

    app.assert_database_has("vats", json!({ "id": standard.id, "is_default": false }))
        .await;
    app.assert_database_has(
        "vats",
        json!({ "id": reduced.id, "description": "Food", "is_default": true }),
    )
    .await;

    app.post("/admin/vat")
        .acting_as(&admin)
        .json(json!({ "name": "Zero", "percent": 0, "is_default": true }))
        .await
        .assert_redirect_to("/admin/vat");

    app.assert_database_has("vats", json!({ "id": reduced.id, "is_default": false }))
        .await;
    app.assert_database_has("vats", json!({ "name": "Zero", "is_default": true }))
        .await;

    Ok(())
}

#[laravel::test]
async fn saving_the_default_keeps_it(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let standard = create!(Vat::factory() { name: "Standard", is_default: true }).await?;

    app.put(format!("/admin/vat/{}", standard.id))
        .acting_as(&admin)
        .json(json!({ "name": "Standard", "percent": 20, "is_default": true }))
        .await
        .assert_redirect_to("/admin/vat");

    app.assert_database_has("vats", json!({ "id": standard.id, "percent": 20, "is_default": true }))
        .await;

    Ok(())
}

#[laravel::test]
async fn vat_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/vat")
        .acting_as(&admin)
        .json(json!({ "name": " ", "percent": null }))
        .await
        .assert_invalid(&["name", "percent"]);

    app.post("/admin/vat")
        .acting_as(&admin)
        .json(json!({ "name": "x".repeat(256), "percent": 101 }))
        .await
        .assert_invalid(&["name", "percent"]);

    app.post("/admin/vat")
        .acting_as(&admin)
        .json(json!({ "name": "Negative", "percent": -1 }))
        .await
        .assert_invalid(&["percent"]);

    app.post("/admin/vat")
        .acting_as(&admin)
        .json(json!({ "name": "Fraction", "percent": 7.5 }))
        .await
        .assert_invalid(&["percent"]);

    app.assert_database_empty("vats").await;

    Ok(())
}

#[laravel::test]
async fn a_vat_name_is_taken_once(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Vat::factory() { name: "Reduced", is_default: true }).await?;
    let standard = create!(Vat::factory() { name: "Standard" }).await?;

    app.post("/admin/vat")
        .acting_as(&admin)
        .json(json!({ "name": "Reduced", "percent": 7, "is_default": true }))
        .await
        .assert_invalid(&["name"]);

    app.put(format!("/admin/vat/{}", standard.id))
        .acting_as(&admin)
        .json(reduced())
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("vats", 2).await;
    app.assert_database_has("vats", json!({ "name": "Reduced", "is_default": true }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_deletes_a_vat_entry(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = create!(Vat::factory() { name: "Reduced" }).await?;

    app.delete(format!("/admin/vat/{}", vat.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Reduced was deleted.")
        .has_count("vats", 0);

    app.delete(format!("/admin/vat/{}", vat.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}
