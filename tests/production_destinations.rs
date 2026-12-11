use app::models::{ProductionDestination, Supplier, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn sftp(supplier: &Supplier) -> serde_json::Value {
    json!({
        "supplier_id": supplier.id,
        "channel": "SFTP",
        "label": "Acme upload",
        "enabled": true,
        "notification_email": "print@acme.test",
        "host": "sftp.acme.test",
        "port": 2222,
        "username": "voenix",
        "host_key_fingerprint": "SHA256:abc",
        "remote_path": "/inbox",
        "secret": "  pass word  ",
        "timeout_seconds": 30,
    })
}

fn spod(supplier: &Supplier) -> serde_json::Value {
    json!({
        "supplier_id": supplier.id,
        "channel": "SPOD",
        "label": "Acme SPOD",
        "enabled": true,
        "environment": "STAGING",
        "secret": "token",
        "timeout_seconds": 60,
    })
}

/// SPOD jobs that block wait for an operator, so a SPOD destination needs someone to alert.
fn app_with_alerts() -> Application {
    app::testing::configure()
        .with_env("OPERATIONS_ALERT_EMAIL", "ops@example.com")
        .create()
}

fn with(mut body: serde_json::Value, changes: serde_json::Value) -> serde_json::Value {
    body.as_object_mut()
        .unwrap()
        .extend(changes.as_object().unwrap().clone());
    body
}

#[laravel::test]
async fn only_administrators_manage_production_destinations(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let destination = ProductionDestination::factory().create().await?;
    let supplier = Supplier::factory().create().await?;

    app.get("/admin/production-destinations")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/admin/production-destinations")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/production-destinations")
        .acting_as(&customer)
        .json(sftp(&supplier))
        .await
        .assert_forbidden();
    app.put(format!("/admin/production-destinations/{}", destination.id))
        .acting_as(&customer)
        .json(sftp(&supplier))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/production-destinations/{}", destination.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("production_destinations", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_the_destinations_by_supplier_without_their_secrets(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let zeta = create!(Supplier::factory() { name: "Zeta" }).await?;
    let acme = create!(Supplier::factory() { name: "Acme" }).await?;
    create!(ProductionDestination::factory() { supplier: &zeta, label: "Zeta upload" }).await?;
    create!(ProductionDestination::factory().spod() { supplier: &acme, label: "Acme SPOD" }).await?;

    app.get("/admin/production-destinations")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/ProductionDestinations/Index")
        .has_count("destinations", 2)
        .equals("destinations.0.label", "Zeta upload")
        .equals("destinations.0.supplier.name", "Zeta")
        .equals("destinations.0.host", "sftp.example.test")
        .missing("destinations.0.secret")
        .equals("destinations.1.channel", "SPOD")
        .equals("destinations.1.environment", "STAGING")
        .missing("destinations.1.secret")
        .has_count("suppliers", 2)
        .equals("suppliers.0.name", "Acme");

    Ok(())
}

#[laravel::test]
async fn an_administrator_adds_an_sftp_destination_with_an_encrypted_password(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(sftp(&supplier))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Acme upload was created.")
        .has_count("destinations", 1);

    app.assert_database_has(
        "production_destinations",
        json!({ "channel": "SFTP", "label": "Acme upload", "port": 2222, "environment": null }),
    )
    .await;
    app.assert_database_missing("production_destinations", json!({ "secret": "  pass word  " }))
        .await;
    let destination = ProductionDestination::query().first_or_fail().await?;
    assert_eq!(destination.secret.as_str(), "  pass word  ");

    Ok(())
}

#[laravel::test(app = app_with_alerts)]
async fn an_administrator_adds_a_spod_destination(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(spod(&supplier))
        .await
        .assert_redirect_to("/admin/production-destinations");

    app.assert_database_has(
        "production_destinations",
        json!({ "channel": "SPOD", "environment": "STAGING", "host": null, "timeout_seconds": 60 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_spod_destination_needs_an_alert_address(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(spod(&supplier))
        .await
        .assert_invalid_messages(&[("channel", "OPERATIONS_ALERT_EMAIL")]);

    app.assert_database_empty("production_destinations").await;

    Ok(())
}

#[laravel::test]
async fn each_channel_requires_its_own_settings_and_refuses_the_others(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(json!({
            "supplier_id": 999,
            "channel": "SFTP",
            "label": " ",
            "port": 0,
            "environment": "STAGING",
            "notification_email": "print@",
            "timeout_seconds": 3601,
        }))
        .await
        .assert_invalid(&[
            "supplier_id",
            "label",
            "host",
            "port",
            "username",
            "host_key_fingerprint",
            "remote_path",
            "environment",
            "notification_email",
            "timeout_seconds",
        ]);

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(with(
            spod(&supplier),
            json!({ "environment": null, "host": "sftp.acme.test" }),
        ))
        .await
        .assert_invalid(&["environment", "host"]);

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(with(sftp(&supplier), json!({ "channel": "FTP" })))
        .await
        .assert_invalid(&["channel"]);

    app.assert_database_empty("production_destinations").await;

    Ok(())
}

#[laravel::test(app = app_with_alerts)]
async fn a_new_destination_needs_its_secret(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;
    let mut without_password = sftp(&supplier);
    without_password.as_object_mut().unwrap().remove("secret");
    let mut without_token = spod(&supplier);
    without_token.as_object_mut().unwrap().remove("secret");

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(without_password)
        .await
        .assert_invalid_messages(&[("secret", "password is required")]);
    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(without_token)
        .await
        .assert_invalid_messages(&[("secret", "access token is required")]);

    app.assert_database_empty("production_destinations").await;

    Ok(())
}

#[laravel::test]
async fn saving_a_destination_keeps_its_secret_unless_a_new_one_is_given(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let destination = create!(ProductionDestination::factory() { secret: "old" }).await?;
    let supplier = Supplier::find_or_fail(destination.supplier_id).await?;
    let mut renamed = with(sftp(&supplier), json!({ "label": "Renamed", "enabled": false }));
    renamed.as_object_mut().unwrap().remove("secret");

    app.put(format!("/admin/production-destinations/{}", destination.id))
        .acting_as(&admin)
        .json(renamed)
        .await
        .assert_redirect_to("/admin/production-destinations");

    let saved = ProductionDestination::find_or_fail(destination.id).await?;
    assert_eq!(saved.label, "Renamed");
    assert!(!saved.enabled);
    assert_eq!(saved.secret.as_str(), "old");

    app.put(format!("/admin/production-destinations/{}", destination.id))
        .acting_as(&admin)
        .json(with(sftp(&supplier), json!({ "secret": "new" })))
        .await
        .assert_redirect_to("/admin/production-destinations");

    let saved = ProductionDestination::find_or_fail(destination.id).await?;
    assert_eq!(saved.secret.as_str(), "new");

    Ok(())
}

#[laravel::test]
async fn channel_and_supplier_are_fixed_once_created(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let destination = ProductionDestination::factory().create().await?;
    let supplier = Supplier::find_or_fail(destination.supplier_id).await?;
    let other = Supplier::factory().create().await?;

    app.put(format!("/admin/production-destinations/{}", destination.id))
        .acting_as(&admin)
        .json(spod(&supplier))
        .await
        .assert_invalid(&["channel"]);
    app.put(format!("/admin/production-destinations/{}", destination.id))
        .acting_as(&admin)
        .json(sftp(&other))
        .await
        .assert_invalid(&["supplier_id"]);

    app.assert_database_has(
        "production_destinations",
        json!({ "id": destination.id, "channel": "SFTP", "supplier_id": supplier.id }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = app_with_alerts)]
async fn a_supplier_has_at_most_one_enabled_spod_destination(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;
    create!(ProductionDestination::factory().spod() { supplier: &supplier }).await?;

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(spod(&supplier))
        .await
        .assert_invalid(&["channel"]);

    app.post("/admin/production-destinations")
        .acting_as(&admin)
        .json(with(spod(&supplier), json!({ "enabled": false })))
        .await
        .assert_redirect_to("/admin/production-destinations");

    app.assert_database_count("production_destinations", 2).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_deletes_a_destination(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let destination = create!(ProductionDestination::factory() { label: "Acme upload" }).await?;

    app.delete(format!("/admin/production-destinations/{}", destination.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Acme upload was deleted.");

    app.assert_database_empty("production_destinations").await;

    Ok(())
}

#[laravel::test]
async fn a_supplier_with_destinations_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let destination = ProductionDestination::factory().create().await?;

    app.delete(format!("/admin/suppliers/{}", destination.supplier_id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["supplier"]);

    app.assert_database_count("suppliers", 1).await;

    Ok(())
}
