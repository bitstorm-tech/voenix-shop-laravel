use app::models::User;
use laravel::testing::prelude::*;

fn taylor() -> serde_json::Value {
    json!({
        "name": "Taylor",
        "email": "Taylor@Example.com",
        "password": "a-long-secret",
        "password_confirmation": "a-long-secret",
        "is_admin": true,
    })
}

#[laravel::test]
async fn a_visitor_registers_as_a_customer_and_is_logged_in(app: Application) -> laravel::Result<()> {
    app.get("/register").await.assert_inertia().component("Auth/Register");

    let response = app.post("/register").form(taylor()).await;

    let user = User::first_where(User::email.eq("taylor@example.com"))
        .await?
        .expect("Taylor is registered");
    assert!(!user.is_admin);

    response.assert_redirect_to("/").assert_authenticated_as(&user);

    app.post("/login")
        .form(json!({ "email": "taylor@example.com", "password": "a-long-secret" }))
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_registration_needs_a_free_email_and_a_confirmed_password(app: Application) -> laravel::Result<()> {
    User::factory()
        .state(|user, _| user.email("taylor@example.com"))
        .create()
        .await?;

    app.post("/register")
        .form(taylor())
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    app.post("/register")
        .form(json!({ "name": "", "email": "abigail@example.com", "password": "short", "password_confirmation": "other" }))
        .await
        .assert_invalid(&["name", "password"])
        .assert_guest();

    app.assert_database_count("users", 1).await;

    Ok(())
}
