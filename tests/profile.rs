use app::mail::{EmailChangeConfirmation, EmailChangeNotice};
use app::models::User;
use laravel::mail;
use laravel::testing::prelude::*;

fn address(city: &str) -> serde_json::Value {
    json!({
        "first_name": "Taylor",
        "last_name": "Otwell",
        "street": "Hauptstraße",
        "house_number": "1",
        "postal_code": "80331",
        "city": city,
        "country": "de",
        "phone": "+49 89 123456",
    })
}

#[laravel::test]
async fn a_customer_sees_the_profile_with_the_shipping_countries(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/profile")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Profile/Edit")
        .equals("profile.email", user.email.as_str())
        .missing("profile.password")
        .has_count("countries", 8);

    Ok(())
}

#[laravel::test]
async fn a_customer_saves_the_addresses(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/profile")
        .acting_as(&user)
        .from("/profile")
        .json(json!({
            "shipping_address": address("München"),
            "has_separate_billing_address": true,
            "billing_address": address("Berlin"),
        }))
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has("status", "profile.addressesSaved");

    let user = User::find_or_fail(user.id).await?;
    let shipping = user.shipping_address.clone().expect("a shipping address");
    assert_eq!(shipping.city.as_deref(), Some("München"));
    assert_eq!(shipping.country.as_deref(), Some("DE"));
    assert_eq!(
        user.billing_address.clone().expect("a billing address").city.as_deref(),
        Some("Berlin")
    );

    app.put("/profile")
        .acting_as(&user)
        .json(json!({
            "shipping_address": { "city": "" },
            "has_separate_billing_address": false,
            "billing_address": address("Berlin"),
        }))
        .await;

    let user = User::find_or_fail(user.id).await?;
    assert!(user.shipping_address.is_none());
    assert!(user.billing_address.is_none());

    Ok(())
}

#[laravel::test]
async fn the_separate_billing_checkbox_stays_ticked_without_an_address(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/profile")
        .acting_as(&user)
        .from("/profile")
        .json(json!({ "has_separate_billing_address": true, "billing_address": { "city": "" } }))
        .await
        .assert_redirect_back_without_errors();

    app.get("/profile")
        .acting_as(&User::find_or_fail(user.id).await?)
        .await
        .assert_inertia()
        .equals("profile.has_separate_billing_address", true)
        .equals("profile.billing_address", json!(null));

    Ok(())
}

#[laravel::test]
async fn an_address_must_have_a_two_letter_country_and_a_phone_number(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut shipping = address("München");
    shipping["country"] = json!("Germany");
    shipping["phone"] = json!("call me");

    app.put("/profile")
        .acting_as(&user)
        .json(json!({ "shipping_address": shipping, "has_separate_billing_address": false }))
        .await
        .assert_invalid(&["shipping_address.country", "shipping_address.phone"]);

    Ok(())
}

#[laravel::test]
async fn a_new_address_takes_effect_once_confirmed_from_its_inbox(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/profile/email")
        .acting_as(&user)
        .from("/profile")
        .form(json!({ "new_email": "New@Example.com", "current_password": "password" }))
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has("status", "profile.changeEmail.success");

    mail.assert_queued_where::<EmailChangeNotice>(|queued| queued.has_to(&user.email));
    let confirmations = mail.queued::<EmailChangeConfirmation>();
    assert!(confirmations[0].has_to("new@example.com"));
    let link = confirmations[0].mailable().url.clone();
    assert_eq!(User::find_or_fail(user.id).await?.email, user.email);

    app.get(link.replace("new%40example.com", "evil%40example.com"))
        .await
        .assert_inertia()
        .equals("outcome", "invalidLink");

    app.get(&link)
        .await
        .assert_inertia()
        .component("Auth/ConfirmChangeEmail")
        .equals("outcome", "pending");
    assert_eq!(User::find_or_fail(user.id).await?.email, user.email);

    app.put(&link).await.assert_redirect();
    app.get(&link).await.assert_inertia().equals("outcome", "confirmed");
    assert_eq!(User::find_or_fail(user.id).await?.email, "new@example.com");

    Ok(())
}

#[laravel::test]
async fn only_the_latest_change_link_works_and_only_once(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let request_change = |email: &'static str| {
        app.post("/profile/email")
            .acting_as(&user)
            .form(json!({ "new_email": email, "current_password": "password" }))
    };

    request_change("first@example.com").await;
    request_change("second@example.com").await;
    let links: Vec<String> = mail
        .queued::<EmailChangeConfirmation>()
        .iter()
        .map(|queued| queued.mailable().url.clone())
        .collect();

    app.get(&links[0])
        .await
        .assert_inertia()
        .equals("outcome", "invalidLink");
    app.put(&links[0]).await.assert_redirect();
    assert_eq!(User::find_or_fail(user.id).await?.email, user.email);

    app.put(&links[1]).await.assert_redirect();
    assert_eq!(User::find_or_fail(user.id).await?.email, "second@example.com");

    let user = User::find_or_fail(user.id).await?;
    app.post("/profile/email")
        .acting_as(&user)
        .form(json!({ "new_email": "third@example.com", "current_password": "password" }))
        .await;
    let third = mail.queued::<EmailChangeConfirmation>()[2].mailable().url.clone();
    app.put(&third).await.assert_redirect();
    app.put(&links[1]).await.assert_redirect();
    assert_eq!(User::find_or_fail(user.id).await?.email, "third@example.com");

    Ok(())
}

#[laravel::test]
async fn an_address_change_needs_the_password_and_a_free_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    app.post("/profile/email")
        .acting_as(&user)
        .form(json!({ "new_email": "new@example.com", "current_password": "wrong" }))
        .await
        .assert_invalid_in("email", &["current_password"]);

    app.post("/profile/email")
        .acting_as(&user)
        .form(json!({ "new_email": other.email, "current_password": "password" }))
        .await
        .assert_invalid_in("email", &["new_email"]);

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_confirmation_fails_when_the_address_was_taken_meanwhile(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/profile/email")
        .acting_as(&user)
        .form(json!({ "new_email": "new@example.com", "current_password": "password" }))
        .await;
    User::factory()
        .state(|user, _| user.email("new@example.com"))
        .create()
        .await?;

    let link = mail.queued::<EmailChangeConfirmation>()[0].mailable().url.clone();
    app.get(&link).await.assert_inertia().equals("outcome", "failed");
    app.put(&link).await.assert_redirect();
    assert_eq!(User::find_or_fail(user.id).await?.email, user.email);

    Ok(())
}
