use app::models::User;
use laravel::testing::prelude::*;

fn credentials(user: &User, password: &str) -> serde_json::Value {
    json!({ "email": user.email, "password": password })
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/admin/countries").await.assert_redirect_to("/login");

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
async fn failed_logins_are_rejected_and_then_throttled(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    for _ in 0..5 {
        app.post("/login")
            .form(credentials(&admin, "wrong"))
            .await
            .assert_invalid(&["email"])
            .assert_guest();
    }

    app.post("/login")
        .form(credentials(&admin, "password"))
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}
