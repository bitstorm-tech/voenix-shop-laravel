use app::models::{PostalAddress, Supplier, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

fn credentials(user: &User, password: &str) -> serde_json::Value {
    json!({ "email": user.email, "password": password })
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/admin/countries").await.assert_redirect_to("/login");
    app.get("/profile").await.assert_redirect_to("/login");

    app.get("/login").await.assert_inertia().component("Auth/Login");
}

#[laravel::test]
async fn an_administrator_logs_in_to_the_admin_and_out_again(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let response = app.post("/login").form(credentials(&admin, "password")).await;
    response
        .assert_redirect_to("/admin/countries")
        .assert_authenticated_as(&admin);

    app.get("/login")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/");

    app.post("/logout")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn logging_out_in_the_shop_returns_to_the_start_page(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.post("/logout?redirect=/")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/")
        .assert_guest();
    app.post("/logout?redirect=%2F%2Fevil.example")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_customer_logs_in_to_the_shop(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.post("/login")
        .form(credentials(&customer, "password"))
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&customer);

    Ok(())
}

#[laravel::test]
async fn a_login_returns_to_the_shop_page_it_was_sent_from(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.get("/login?redirect=/wizard")
        .await
        .assert_inertia()
        .equals("redirect", "/wizard");
    app.get("/register?redirect=/wizard")
        .await
        .assert_inertia()
        .equals("redirect", "/wizard");

    app.post("/login")
        .form(json!({ "email": customer.email, "password": "password", "redirect": "/wizard" }))
        .await
        .assert_redirect_to("/wizard")
        .assert_authenticated_as(&customer);

    Ok(())
}

#[laravel::test]
async fn a_login_ignores_a_redirect_to_another_site(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    for (redirect, query) in [
        ("https://evil.example", "https%3A%2F%2Fevil.example"),
        ("//evil.example", "%2F%2Fevil.example"),
        ("/\\evil.example", "%2F%5Cevil.example"),
        ("/\t/evil.example", "%2F%09%2Fevil.example"),
        ("wizard", "wizard"),
    ] {
        app.get(format!("/login?redirect={query}"))
            .await
            .assert_inertia()
            .equals("redirect", serde_json::Value::Null);

        app.post("/login")
            .form(json!({ "email": customer.email, "password": "password", "redirect": redirect }))
            .await
            .assert_invalid(&["redirect"])
            .assert_guest();
    }

    Ok(())
}

#[laravel::test]
async fn an_unknown_address_and_a_wrong_password_fail_alike(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    app.post("/login")
        .form(credentials(&customer, "wrong"))
        .await
        .assert_invalid_messages(&[("email", "auth.login.errors.invalid")])
        .assert_guest();

    app.post("/login")
        .form(json!({ "email": "nobody@example.com", "password": "password" }))
        .await
        .assert_invalid_messages(&[("email", "auth.login.errors.invalid")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn wrong_passwords_lock_the_account_until_it_regains_an_attempt(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    for _ in 0..15 {
        app.post("/login")
            .form(credentials(&customer, "wrong"))
            .await
            .assert_invalid_messages(&[("email", "auth.login.errors.invalid")]);
    }

    app.post("/login")
        .form(credentials(&customer, "password"))
        .await
        .assert_invalid_messages(&[("email", "auth.login.errors.lockedOut")])
        .assert_guest();

    app.travel(1.minutes());
    app.post("/login")
        .form(credentials(&customer, "password"))
        .await
        .assert_authenticated_as(&customer);

    Ok(())
}

#[laravel::test]
async fn the_menu_knows_the_name_and_the_portals_of_the_user(app: Application) -> laravel::Result<()> {
    let supplier = Supplier::factory().create().await?;
    let customer = create!(User::factory() {
        shipping_address: Json(PostalAddress {
            first_name: Some("Ada".to_owned()),
            last_name: None,
            street: None,
            house_number: None,
            postal_code: None,
            city: None,
            country: None,
            phone: None,
        }),
    })
    .await?;
    let supplier_login = User::factory().supplier_login(supplier.id).create().await?;

    app.get("/")
        .acting_as(&customer)
        .await
        .assert_inertia()
        .equals("auth.user.first_name", "Ada")
        .equals("auth.user.is_supplier", false);
    app.get("/")
        .acting_as(&supplier_login)
        .await
        .assert_inertia()
        .equals("auth.user.first_name", json!(null))
        .equals("auth.user.is_supplier", true);
    app.get("/admin").await.assert_redirect_to("/admin/orders");
    app.get("/supplier")
        .await
        .assert_redirect_to("/supplier/production-jobs");

    Ok(())
}
