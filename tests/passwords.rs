use app::mail::{PasswordChanged, PasswordReset};
use app::models::User;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_forgotten_password_is_reset_through_the_mailed_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;
    app.get("/forgot-password")
        .await
        .assert_inertia()
        .component("Auth/ForgotPassword");

    for email in [user.email.as_str(), "nobody@example.com"] {
        app.post("/forgot-password")
            .from("/forgot-password")
            .form(json!({ "email": email }))
            .await
            .assert_redirect_back_without_errors()
            .assert_session_has("status", "auth.forgotPassword.success");
    }
    mail.assert_queued_times::<PasswordReset>(1);

    let link = mail.queued::<PasswordReset>()[0].mailable().url.clone();
    app.get(&link)
        .await
        .assert_inertia()
        .component("Auth/NewPassword")
        .equals("invited", false)
        .equals("email", user.email.as_str())
        .equals("valid", true);

    let token = link
        .split("/reset-password/")
        .nth(1)
        .and_then(|rest| rest.split('?').next())
        .unwrap();
    app.post("/reset-password")
        .from(&link)
        .form(json!({
            "token": token,
            "email": user.email,
            "password": "a-new-secret",
            "password_confirmation": "a-new-secret",
        }))
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has("status", "passwordSet");
    mail.assert_queued::<PasswordChanged>();

    app.get(&link).await.assert_inertia().equals("valid", false);
    app.post("/login")
        .form(json!({ "email": user.email, "password": "a-new-secret" }))
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_wrong_reset_token_changes_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/reset-password")
        .form(json!({
            "token": "guessed",
            "email": user.email,
            "password": "a-new-secret",
            "password_confirmation": "a-new-secret",
        }))
        .await
        .assert_invalid(&["email"]);

    app.post("/login")
        .form(json!({ "email": user.email, "password": "password" }))
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_customer_changes_the_password_with_the_current_one(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.put("/profile/password")
        .acting_as(&user)
        .form(
            json!({ "current_password": "wrong", "password": "a-new-secret", "password_confirmation": "a-new-secret" }),
        )
        .await
        .assert_invalid_in("password", &["current_password"]);
    mail.assert_nothing_sent();

    app.put("/profile/password")
        .acting_as(&user)
        .from("/profile")
        .form(json!({ "current_password": "password", "password": "a-new-secret", "password_confirmation": "a-new-secret" }))
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has("status", "profile.changePassword.success");
    mail.assert_queued_where::<PasswordChanged>(|queued| queued.has_to(&user.email));

    app.post("/login")
        .form(json!({ "email": user.email, "password": "a-new-secret" }))
        .await
        .assert_authenticated_as(&user);

    Ok(())
}
