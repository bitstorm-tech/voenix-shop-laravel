use app::mail::SupplierInvitation;
use app::models::{Supplier, User};
use laravel::mail;
use laravel::testing::prelude::*;

async fn user_with_email(email: &str) -> laravel::Result<User> {
    Ok(User::first_where(User::email.eq(email))
        .await?
        .expect("the user exists"))
}

#[laravel::test]
async fn only_administrators_manage_supplier_logins(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let supplier = Supplier::factory().create().await?;
    let login = User::factory().supplier_login(supplier.id).create().await?;

    app.post(format!("/admin/suppliers/{}/logins", supplier.id))
        .acting_as(&customer)
        .json(json!({ "email": "jobs@example.com" }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/supplier-logins/{}", login.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("users", 2).await;

    Ok(())
}

#[laravel::test]
async fn an_invited_supplier_login_sets_its_password_and_signs_in(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;

    app.post(format!("/admin/suppliers/{}/logins", supplier.id))
        .acting_as(&admin)
        .json(json!({ "email": "Jobs@Example.com" }))
        .await
        .assert_redirect_to("/admin/suppliers");

    let login = user_with_email("jobs@example.com").await?;
    assert_eq!(login.supplier_id, Some(supplier.id));
    assert!(login.is_only_supplier_login());

    app.get("/admin/suppliers")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .first("suppliers", |supplier| {
            supplier
                .first("logins", |login| {
                    login.equals("email", "jobs@example.com").missing("password").etc()
                })
                .etc()
        });

    let link = mail.queued::<SupplierInvitation>()[0].mailable().url.clone();
    assert!(link.contains("invited=true"));
    app.get(&link)
        .await
        .assert_inertia()
        .component("Auth/NewPassword")
        .equals("invited", true)
        .equals("valid", true);

    let token = link
        .split("/reset-password/")
        .nth(1)
        .and_then(|rest| rest.split('?').next())
        .unwrap();
    app.post("/reset-password")
        .form(json!({
            "token": token,
            "email": "jobs@example.com",
            "password": "a-long-secret",
            "password_confirmation": "a-long-secret",
        }))
        .await
        .assert_valid(&["email", "password"]);

    app.post("/login")
        .form(json!({ "email": "jobs@example.com", "password": "a-long-secret" }))
        .await
        .assert_authenticated_as(&login);

    Ok(())
}

#[laravel::test]
async fn a_confirmed_account_is_linked_and_keeps_its_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;
    let customer = User::factory().create().await?;

    app.post(format!("/admin/suppliers/{}/logins", supplier.id))
        .acting_as(&admin)
        .json(json!({ "email": customer.email }))
        .await
        .assert_redirect_to("/admin/suppliers");

    assert_eq!(user_with_email(&customer.email).await?.supplier_id, Some(supplier.id));
    mail.assert_nothing_sent();

    app.post(format!("/admin/suppliers/{}/logins", supplier.id))
        .acting_as(&admin)
        .json(json!({ "email": customer.email }))
        .await
        .assert_invalid(&["email"]);

    app.delete(format!("/admin/supplier-logins/{}", customer.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/suppliers");

    assert_eq!(user_with_email(&customer.email).await?.supplier_id, None);

    Ok(())
}

#[laravel::test]
async fn an_unconfirmed_account_is_invited_and_loses_its_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;
    let stranger = User::factory().unverified().create().await?;

    app.post(format!("/admin/suppliers/{}/logins", supplier.id))
        .acting_as(&admin)
        .json(json!({ "email": stranger.email }))
        .await
        .assert_redirect_to("/admin/suppliers");

    mail.assert_queued_where::<SupplierInvitation>(|queued| queued.has_to(&stranger.email));
    app.post("/login")
        .form(json!({ "email": stranger.email, "password": "password" }))
        .await
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn revoking_a_pure_supplier_login_deletes_it_and_frees_the_supplier(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;
    let login = User::factory().supplier_login(supplier.id).create().await?;

    app.delete(format!("/admin/suppliers/{}", supplier.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["supplier"]);

    app.delete(format!("/admin/supplier-logins/{}", admin.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    app.delete(format!("/admin/supplier-logins/{}", login.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/suppliers");
    app.assert_database_missing("users", json!({ "id": login.id })).await;

    app.delete(format!("/admin/suppliers/{}", supplier.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/suppliers");

    Ok(())
}

#[laravel::test]
async fn the_logins_of_a_supplier_are_listed_oldest_first(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let supplier = Supplier::factory().create().await?;
    let newer = User::factory().supplier_login(supplier.id).create().await?;
    let older = laravel::model::create!(User::factory().supplier_login(supplier.id) {
        created_at: laravel::now() - 1.day(),
    })
    .await?;

    app.get("/admin/suppliers")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("suppliers.0.logins.0.id", older.id)
        .equals("suppliers.0.logins.1.id", newer.id);

    Ok(())
}
