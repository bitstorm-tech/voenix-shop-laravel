use app::models::User;
use laravel::db;
use laravel::http::client;
use laravel::testing::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn queued_mail() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .with_env("MAIL_MAILER", "sweego")
        .with_env("SWEEGO_API_KEY", "key")
        .create()
}

fn refuse_mail(number: usize) -> laravel::Result<()> {
    let count = AtomicUsize::new(0);
    db::default_connection()?.before_executing(move |query| {
        if query.sql.to_lowercase().contains("insert into \"jobs\"")
            && count.fetch_add(1, Ordering::Relaxed) + 1 == number
        {
            return Err(laravel::Error::msg("Queue unavailable"));
        }
        Ok(())
    });
    Ok(())
}

fn registration() -> serde_json::Value {
    json!({"email":"new@example.com","password":"a-long-secret","password_confirmation":"a-long-secret"})
}

fn change() -> serde_json::Value {
    json!({"new_email":"change@example.com","current_password":"password"})
}

#[laravel::test(app = queued_mail)]
async fn registration_survives_a_queue_failure_and_can_resend(app: Application) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests();
    refuse_mail(1)?;
    let response = app.post("/register").form(registration()).await;
    let user = User::first_where(User::email.eq("new@example.com")).await?.unwrap();
    response
        .assert_redirect_to("/verify-email")
        .assert_authenticated_as(&user)
        .assert_session_has("status", "auth.register.errors.mailDeliveryFailed");
    app.assert_database_count("jobs", 0).await;
    refuse_mail(1)?;
    app.post("/verify-email")
        .from("/verify-email")
        .with_cookies_from(&response)
        .await
        .assert_session_has("status", "auth.confirmEmail.resendFailed");
    app.post("/verify-email")
        .from("/verify-email")
        .with_cookies_from(&response)
        .await
        .assert_session_has("status", "auth.confirmEmail.resent");
    app.assert_database_count("jobs", 1).await;
    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test(app = queued_mail)]
async fn a_failed_email_change_can_be_requested_again(app: Application) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests();
    let user = User::factory().create().await?;
    refuse_mail(1)?;
    let request = || {
        app.post("/profile/email")
            .from("/profile")
            .acting_as(&user)
            .form(change())
    };
    request().await.assert_invalid_in("email", &["new_email"]);
    app.assert_database_count("jobs", 0).await;
    assert_eq!(User::find_or_fail(user.id).await?.email, user.email);
    request()
        .await
        .assert_session_has("status", "profile.changeEmail.success");
    app.assert_database_count("jobs", 2).await;
    assert_eq!(User::find_or_fail(user.id).await?.email, user.email);
    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test(app = queued_mail)]
async fn a_late_provider_refusal_is_visible_and_both_links_can_be_requested_again(
    app: Application,
) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests().with("api.sweego.io/send", 422);
    let user = User::factory().create().await?;
    let registration = app.post("/register").form(registration()).await;
    registration.assert_redirect_to("/verify-email");
    let request = || {
        app.post("/profile/email")
            .from("/profile")
            .acting_as(&user)
            .form(change())
    };
    request()
        .await
        .assert_session_has("status", "profile.changeEmail.success");
    http.assert_nothing_sent();
    app.assert_database_count("jobs", 3).await;
    app.command("queue:work --stop-when-empty").await.assert_successful();
    http.assert_sent_count(3);
    app.assert_database_count("failed_jobs", 3).await;
    app.assert_database_count("jobs", 0).await;
    assert_eq!(User::find_or_fail(user.id).await?.email, user.email);
    app.post("/verify-email")
        .from("/verify-email")
        .with_cookies_from(&registration)
        .await
        .assert_session_has("status", "auth.confirmEmail.resent");
    request()
        .await
        .assert_session_has("status", "profile.changeEmail.success");
    app.assert_database_count("jobs", 3).await;
    Ok(())
}

#[laravel::test(app = queued_mail)]
async fn failure_of_the_notice_does_not_invalidate_the_queued_confirmation(app: Application) -> laravel::Result<()> {
    let _http = client::fake().prevent_stray_requests();
    let user = User::factory().create().await?;
    refuse_mail(2)?;
    app.post("/profile/email")
        .from("/profile")
        .acting_as(&user)
        .form(change())
        .await
        .assert_session_has("status", "profile.changeEmail.success");
    app.assert_database_count("jobs", 1).await;
    let pending = User::find_or_fail(user.id).await?;
    assert_eq!(pending.email, user.email);
    assert_eq!(pending.pending_email.as_deref(), Some("change@example.com"));
    Ok(())
}
