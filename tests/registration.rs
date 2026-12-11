use app::mail::AccountConfirmation;
use app::models::User;
use laravel::auth::MustVerifyEmail;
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
async fn a_visitor_registers_signed_in_and_confirms_the_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.get("/register").await.assert_inertia().component("Auth/Register");

    let registered = app.post("/register").from("/register").form(taylor()).await;
    registered.assert_redirect_to("/verify-email");

    let user = taylor_in_database().await?;
    registered.assert_authenticated_as(&user);
    assert!(!user.is_admin);
    assert!(user.is_customer);
    assert!(!user.has_verified_email());

    app.get("/verify-email")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Auth/ConfirmEmail")
        .equals("email", "taylor@example.com")
        .equals("confirmed", false);

    let link = mail.queued::<AccountConfirmation>()[0].mailable().url.clone();
    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");
    assert!(taylor_in_database().await?.has_verified_email());

    app.get("/verify-email")
        .acting_as(&taylor_in_database().await?)
        .await
        .assert_inertia()
        .equals("confirmed", true);

    Ok(())
}

#[laravel::test]
async fn a_link_opened_signed_out_confirms_after_signing_in(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.post("/register").form(taylor()).await;
    let link = mail.queued::<AccountConfirmation>()[0].mailable().url.clone();

    let opened = app.get(&link).await;
    opened.assert_redirect_to("/login");
    assert!(!taylor_in_database().await?.has_verified_email());

    let signed_in = app
        .post("/login")
        .with_cookies_from(&opened)
        .form(json!({ "email": "taylor@example.com", "password": "a-long-secret" }))
        .await;
    signed_in.assert_redirect_to(&link);
    app.get(&link)
        .with_cookies_from(&signed_in)
        .await
        .assert_redirect_to("/verify-email");
    assert!(taylor_in_database().await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn an_unconfirmed_customer_signs_in_to_the_notice(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.post("/login")
        .form(json!({ "email": user.email, "password": "password", "redirect": "/cart" }))
        .await
        .assert_redirect_to("/verify-email")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_stranger_cannot_have_the_owner_confirm_the_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.post("/register").form(taylor()).await;
    let link = mail.queued::<AccountConfirmation>()[0].mailable().url.clone();
    let owner = User::factory().create().await?;

    app.get(&link)
        .acting_as(&owner)
        .await
        .assert_redirect_to("/verify-email");
    app.get(&link).await.assert_redirect_to("/login");
    assert!(!taylor_in_database().await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn a_confirmation_link_is_refused_once_tampered_with_or_expired(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.post("/register").form(taylor()).await;
    let link = mail.queued::<AccountConfirmation>()[0].mailable().url.clone();
    let user = taylor_in_database().await?;

    app.get(link.replace("expires=", "expires=1"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email")
        .assert_session_has("status", "auth.confirmEmail.invalidLink");

    app.travel(61.minutes());
    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email")
        .assert_session_has("status", "auth.confirmEmail.invalidLink");
    assert!(!taylor_in_database().await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn a_registered_address_cannot_be_registered_again(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    for user in [User::factory(), User::factory().unverified()] {
        let user = user.create().await?;

        app.post("/register")
            .form(json!({
                "email": user.email.to_uppercase(),
                "password": "a-long-secret",
                "password_confirmation": "a-long-secret",
            }))
            .await
            .assert_invalid_messages(&[("email", "auth.register.errors.emailTaken")])
            .assert_guest();
    }

    app.post("/register")
        .form(json!({ "email": "abigail@example.com", "password": "short", "password_confirmation": "other" }))
        .await
        .assert_invalid(&["password"]);

    app.assert_database_count("users", 2).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_new_confirmation_link_goes_only_to_an_unconfirmed_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let unconfirmed = User::factory().unverified().create().await?;
    let confirmed = User::factory().create().await?;

    for user in [&unconfirmed, &confirmed] {
        app.post("/verify-email")
            .from("/verify-email")
            .acting_as(user)
            .await
            .assert_redirect_back_without_errors()
            .assert_session_has("status", "auth.confirmEmail.resent");
    }

    mail.assert_queued_times::<AccountConfirmation>(1);
    mail.assert_queued_where::<AccountConfirmation>(|queued| queued.has_to(&unconfirmed.email));

    Ok(())
}

#[laravel::test]
async fn an_unconfirmed_customer_shops_with_the_account_only_once_confirmed(app: Application) -> laravel::Result<()> {
    let unconfirmed = User::factory().unverified().create().await?;
    let confirmed = User::factory().create().await?;

    for path in ["/cart", "/checkout", "/orders", "/profile", "/magic-coin-request"] {
        app.get(path)
            .acting_as(&unconfirmed)
            .await
            .assert_redirect_to("/verify-email");
    }
    app.post("/cart/items")
        .acting_as(&unconfirmed)
        .await
        .assert_redirect_to("/verify-email");
    app.post("/generated-images")
        .acting_as(&unconfirmed)
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    app.get("/cart").await.assert_ok();
    app.get("/cart").acting_as(&confirmed).await.assert_ok();
    app.get("/").acting_as(&unconfirmed).await.assert_ok();

    Ok(())
}
