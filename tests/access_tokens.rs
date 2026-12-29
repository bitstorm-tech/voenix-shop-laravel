use app::models::{AccessToken, Country, User};
use laravel::model::update;
use laravel::testing::prelude::*;

const NAME: &str = "Claude Code on my laptop";

async fn admin_token() -> laravel::Result<(User, String)> {
    let admin = User::factory().admin().create().await?;
    let (_, plain) = AccessToken::issue(&admin, NAME).await?;

    Ok((admin, plain))
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

#[laravel::test]
async fn an_admin_creates_a_token_that_is_shown_once_and_stored_only_as_a_hash(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let response = app
        .post("/admin/access-tokens")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .json(json!({ "name": NAME }))
        .await;
    response.assert_ok();
    let plain = response.json()["props"]["created"]["token"]
        .as_str()
        .expect("the answer carries the token")
        .to_owned();
    assert!(plain.starts_with("vnx_"));

    let token = AccessToken::first_where(AccessToken::name.eq(NAME))
        .await?
        .expect("the token is stored");
    assert_eq!(token.user_id, admin.id);
    assert_ne!(token.token_hash, plain);
    assert_eq!(
        AccessToken::find_by_plain(&plain).await?.map(|found| found.id),
        Some(token.id)
    );

    app.get("/admin/access-tokens")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_dont_see(&plain)
        .assert_inertia()
        .component("Admin/AccessTokens/Index")
        .equals("created", serde_json::Value::Null)
        .first("tokens", |token| {
            token
                .equals("name", NAME)
                .equals("user_email", admin.email.as_str())
                .equals("last_used_at", serde_json::Value::Null)
                .missing("token_hash")
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn a_token_needs_a_name(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/access-tokens")
        .acting_as(&admin)
        .json(json!({ "name": "   " }))
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/access-tokens")
        .acting_as(&admin)
        .json(json!({ "name": "x".repeat(101) }))
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("access_tokens", 0).await;

    Ok(())
}

#[laravel::test]
async fn only_administrators_manage_tokens(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    admin_token().await?;
    let token = AccessToken::first_where(AccessToken::name.eq(NAME))
        .await?
        .expect("stored");

    app.get("/admin/access-tokens")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/access-tokens")
        .acting_as(&customer)
        .json(json!({ "name": NAME }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/access-tokens/{}", token.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("access_tokens", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_revoked_token_stops_working_at_once(app: Application) -> laravel::Result<()> {
    let (admin, plain) = admin_token().await?;
    let token = AccessToken::first_where(AccessToken::name.eq(NAME))
        .await?
        .expect("stored");

    app.get("/admin/countries")
        .header("authorization", bearer(&plain))
        .await
        .assert_ok();

    app.delete(format!("/admin/access-tokens/{}", token.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/access-tokens");

    app.get("/admin/countries")
        .header("authorization", bearer(&plain))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_token_is_refused_when_unknown_and_forbidden_once_its_user_is_no_admin(
    app: Application,
) -> laravel::Result<()> {
    let (mut admin, plain) = admin_token().await?;

    for header in ["Bearer vnx_unknown", "Bearer nonsense", "Bearer", "bearer  "] {
        app.get("/admin/countries")
            .header("authorization", header)
            .await
            .assert_unauthorized();
    }

    update!(admin { is_admin: false }).await?;
    app.get("/admin/countries")
        .header("authorization", bearer(&plain))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_token_writes_an_open_route_without_csrf_and_is_stamped_once_a_minute(
    app: Application,
) -> laravel::Result<()> {
    let (_, plain) = admin_token().await?;

    app.post("/admin/countries")
        .header("authorization", bearer(&plain))
        .header("sec-fetch-site", "cross-site")
        .json(json!({ "name": "Denmark", "code": "DK", "shipping_cost_cents": 690 }))
        .await
        .assert_redirect_to("/admin/countries");
    assert!(Country::shipping_to("DK").await?.is_some());

    let used = AccessToken::first_where(AccessToken::name.eq(NAME))
        .await?
        .expect("stored");
    let first_use = used.last_used_at.expect("the use is stamped");

    app.get("/admin/countries")
        .header("authorization", bearer(&plain))
        .await
        .assert_ok();
    let again = AccessToken::first_where(AccessToken::name.eq(NAME))
        .await?
        .expect("stored");
    assert_eq!(again.last_used_at, Some(first_use));

    Ok(())
}

#[laravel::test]
async fn a_token_reaches_no_order_production_or_token_route_even_with_an_admin_session(
    app: Application,
) -> laravel::Result<()> {
    let (admin, plain) = admin_token().await?;
    let session = app
        .post("/login")
        .form(json!({ "email": admin.email, "password": "password" }))
        .await;

    for path in [
        "/admin/orders",
        "/admin/production-jobs",
        "/admin/access-tokens",
        "/admin/magic-coin-requests",
    ] {
        app.get(path)
            .header("authorization", bearer(&plain))
            .header("accept", "application/json")
            .with_cookies_from(&session)
            .await
            .assert_unauthorized();
    }
    app.post("/admin/access-tokens")
        .header("authorization", bearer(&plain))
        .header("accept", "application/json")
        .with_cookies_from(&session)
        .json(json!({ "name": "second" }))
        .await
        .assert_unauthorized();

    app.get("/admin/orders").with_cookies_from(&session).await.assert_ok();
    app.assert_database_count("access_tokens", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_session_still_needs_its_csrf_token(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/countries")
        .acting_as(&admin)
        .header("sec-fetch-site", "cross-site")
        .json(json!({ "name": "Denmark", "code": "DK", "shipping_cost_cents": 690 }))
        .await
        .assert_forbidden()
        .assert_header("x-csrf-error", "token-mismatch");
    assert!(Country::shipping_to("DK").await?.is_none());

    Ok(())
}
