use app::mail::AccountConfirmation;
use app::models::User;
use laravel::mail;
use laravel::testing::prelude::*;

fn taylor() -> serde_json::Value {
    json!({
        "email": "Taylor@Example.com",
        "password": "a-long-secret",
        "password_confirmation": "a-long-secret",
        "is_admin": true,
    })
}

async fn taylor_in_database() -> laravel::Result<User> {
    Ok(User::first_where(User::email.eq("taylor@example.com"))
        .await?
        .expect("Taylor is registered"))
}

#[laravel::test]
async fn a_visitor_registers_and_signs_in_once_the_address_is_confirmed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.get("/register").await.assert_inertia().component("Auth/Register");

    app.post("/register")
        .from("/register")
        .form(taylor())
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has("status", "auth.register.success")
        .assert_guest();

    let user = taylor_in_database().await?;
    assert!(!user.is_admin);
    assert!(user.is_customer);
    assert!(!user.has_verified_email());

    app.post("/login")
        .form(json!({ "email": "taylor@example.com", "password": "a-long-secret" }))
        .await
        .assert_invalid_messages(&[("email", "auth.login.errors.emailNotConfirmed")])
        .assert_guest();

    let link = mail.queued::<AccountConfirmation>()[0].mailable().url.clone();
    app.get(&link)
        .await
        .assert_inertia()
        .component("Auth/ConfirmEmail")
        .equals("outcome", "pending");
    assert!(!taylor_in_database().await?.has_verified_email());

    app.put(&link).await.assert_redirect();
    app.get(&link).await.assert_inertia().equals("outcome", "confirmed");
    assert!(taylor_in_database().await?.has_verified_email());

    app.post("/login")
        .form(json!({ "email": "taylor@example.com", "password": "a-long-secret" }))
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_confirmation_link_is_refused_once_tampered_with_or_expired(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.post("/register").form(taylor()).await;
    let link = mail.queued::<AccountConfirmation>()[0].mailable().url.clone();
    let user = taylor_in_database().await?;

    app.get(link.replace(&format!("/confirm-email/{}", user.id), "/confirm-email/999"))
        .await
        .assert_not_found();

    app.travel(25.hours());
    app.get(&link).await.assert_inertia().equals("outcome", "invalidLink");
    app.put(&link).await.assert_redirect();
    assert!(!taylor_in_database().await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn a_confirmed_address_cannot_be_registered_again(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    User::factory()
        .state(|user, _| user.email("taylor@example.com"))
        .create()
        .await?;

    app.post("/register")
        .form(taylor())
        .await
        .assert_invalid_messages(&[("email", "auth.register.errors.emailTaken")]);

    app.post("/register")
        .form(json!({ "email": "abigail@example.com", "password": "short", "password_confirmation": "other" }))
        .await
        .assert_invalid(&["password"]);

    app.assert_database_count("users", 1).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn registering_an_unconfirmed_address_again_replaces_its_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let stranger = User::factory()
        .unverified()
        .state(|user, _| user.email("taylor@example.com"))
        .create()
        .await?;

    app.post("/register").form(taylor()).await.assert_valid(&["email"]);

    app.assert_database_count("users", 1).await;
    let link = mail.queued::<AccountConfirmation>()[0].mailable().url.clone();
    app.put(&link).await.assert_redirect();
    app.post("/login")
        .form(json!({ "email": "taylor@example.com", "password": "a-long-secret" }))
        .await
        .assert_authenticated_as(&stranger);

    Ok(())
}

#[laravel::test]
async fn a_new_confirmation_link_goes_only_to_an_unconfirmed_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    User::factory()
        .unverified()
        .state(|user, _| user.email("taylor@example.com"))
        .create()
        .await?;
    User::factory()
        .state(|user, _| user.email("abigail@example.com"))
        .create()
        .await?;

    for email in ["Taylor@example.com", "abigail@example.com", "nobody@example.com"] {
        app.post("/email-confirmations")
            .from("/login")
            .form(json!({ "email": email }))
            .await
            .assert_redirect_back_without_errors()
            .assert_session_has("status", "auth.resendConfirmation.success");
    }

    mail.assert_queued_times::<AccountConfirmation>(1);
    mail.assert_queued_where::<AccountConfirmation>(|queued| queued.has_to("taylor@example.com"));

    Ok(())
}
