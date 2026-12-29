use app::models::{PostalAddress, Supplier, User};
use laravel::db::Json;
use laravel::hash::PasswordHash;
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
async fn an_administrator_logs_in_to_the_shop_and_out_again(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let response = app.post("/login").form(credentials(&admin, "password")).await;
    response.assert_redirect_to("/").assert_authenticated_as(&admin);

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
async fn only_a_pure_supplier_login_lands_on_its_jobs(app: Application) -> laravel::Result<()> {
    let supplier = Supplier::factory().create().await?;
    let supplier_login = User::factory().supplier_login(supplier.id).create().await?;
    let admin_supplier = create!(User::factory().admin() { supplier_id: supplier.id }).await?;

    app.post("/login")
        .form(credentials(&supplier_login, "password"))
        .await
        .assert_redirect_to("/supplier/production-jobs");
    app.post("/login")
        .form(credentials(&admin_supplier, "password"))
        .await
        .assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn a_page_of_another_role_sends_back_to_the_shop(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let admin = User::factory().admin().create().await?;

    for path in ["/admin/countries", "/admin/orders", "/supplier/production-jobs"] {
        app.get(path).acting_as(&customer).await.assert_redirect_to("/");
    }
    app.get("/supplier/production-jobs")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/");
    app.get("/admin/countries")
        .acting_as(&customer)
        .header("accept", "application/json")
        .await
        .assert_forbidden();
    app.delete("/admin/countries/1")
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}

fn app_with_browser_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_EXPIRE_ON_CLOSE", "true")
        .create()
}

#[laravel::test(app = app_with_browser_sessions)]
async fn a_login_lasts_until_the_browser_closes(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    let response = app.post("/login").form(credentials(&customer, "password")).await;

    let session_cookie = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|cookie| cookie.contains("_session="))
        .expect("the login sets the session cookie")
        .to_lowercase();
    assert!(!session_cookie.contains("max-age") && !session_cookie.contains("expires"));
    assert!(include_str!("../.env.example").contains("SESSION_EXPIRE_ON_CLOSE=true"));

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
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
        .assert_guest();

    app.post("/login")
        .form(json!({ "email": "nobody@example.com", "password": "password" }))
        .await
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn wrong_passwords_lock_the_account_until_it_regains_an_attempt(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    for _ in 0..5 {
        app.post("/login")
            .form(credentials(&customer, "wrong"))
            .await
            .assert_invalid_messages(&[("email", "These credentials do not match our records.")]);
    }

    app.post("/login")
        .form(credentials(&customer, "password"))
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    app.travel(1.minutes());
    app.post("/login")
        .form(credentials(&customer, "password"))
        .await
        .assert_authenticated_as(&customer);

    Ok(())
}

#[laravel::test]
async fn a_login_error_comes_in_the_language_of_the_shop(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;

    for _ in 0..5 {
        app.post("/login")
            .header("accept-language", "de")
            .form(credentials(&customer, "wrong"))
            .await
            .assert_invalid_messages(&[("email", "Ungültige E-Mail oder Passwort")]);
    }

    app.freeze_time();
    app.post("/login")
        .header("accept-language", "de")
        .form(credentials(&customer, "password"))
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn an_expired_form_goes_back_with_a_notice(app: Application) {
    let response = app
        .post("/login")
        .from("/login")
        .header("sec-fetch-site", "cross-site")
        .header("x-inertia", "true")
        .header("accept-language", "de")
        .form(json!({ "email": "ada@example.com", "password": "password" }))
        .await;
    response.assert_status(303).assert_redirect_to("/login");

    app.get("/login")
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .equals("notice", "Die Seite ist abgelaufen. Bitte versuche es erneut.");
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

/// "old secret" as the TypeScript shop stored it, made with Node's `pbkdf2` and 1000 iterations.
const LEGACY_HASH: &str = "v1$1000$MDEyMzQ1Njc4OWFiY2RlZg$3Awqj0Sm0lHb04efDFBKyjI3pQa+eJPr/jTnIfDOxKk";

#[laravel::test]
async fn a_customer_from_the_old_shop_logs_in_with_the_old_password(app: Application) -> laravel::Result<()> {
    let customer = create!(User::factory() { password: PasswordHash::from(LEGACY_HASH) }).await?;

    app.post("/login")
        .form(credentials(&customer, "old secret"))
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&customer);

    let customer = User::find_or_fail(customer.id).await?;
    assert!(laravel::hash::check("old secret", &customer.password).await);
    app.post("/login")
        .form(credentials(&customer, "old secret"))
        .await
        .assert_authenticated_as(&customer);

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_for_an_old_hash_counts_as_a_failed_attempt(app: Application) -> laravel::Result<()> {
    let customer = create!(User::factory() { password: PasswordHash::from(LEGACY_HASH) }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form(credentials(&customer, "wrong"))
            .await
            .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
            .assert_guest();
    }

    app.post("/login")
        .form(credentials(&customer, "old secret"))
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_mangled_old_hash_never_matches(app: Application) -> laravel::Result<()> {
    let valid = LEGACY_HASH;
    let truncated = valid[..valid.len() - 4].to_owned();
    let mangled = [
        "v1$".to_owned(),
        "v1$1000$$".to_owned(),
        valid.replacen("v1$1000", "v1$0", 1),
        valid.replacen("v1$1000", "v1$+1000", 1),
        valid.replacen("v1$1000", "v1$9999999999", 1),
        valid.replacen("v1$", "v2$", 1),
        format!("{valid}$extra"),
        format!("{valid}=="),
        valid.replace('$', "$!"),
        truncated,
    ];

    for hash in mangled {
        let customer = create!(User::factory() { password: PasswordHash::from(hash) }).await?;

        app.post("/login")
            .form(credentials(&customer, "old secret"))
            .await
            .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
            .assert_guest();
    }

    Ok(())
}

// The forms catch this error page with `onHttpException`, or it would replace the form...
#[laravel::test]
async fn a_throttled_account_form_answers_with_the_error_page(app: Application) {
    for (path, allowed) in [("/login", 20), ("/register", 5), ("/forgot-password", 5)] {
        for _ in 0..allowed {
            app.post(path)
                .form(json!({ "email": "nobody" }))
                .await
                .assert_invalid(&["email"]);
        }

        app.post(path)
            .form(json!({ "email": "nobody" }))
            .await
            .assert_status(429)
            .assert_inertia()
            .component("Error");
    }
}
