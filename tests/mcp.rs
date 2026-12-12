use std::collections::BTreeSet;

use app::models::{AccessToken, Country, Order, Supplier, User};
use app::support::mcp::ENDPOINTS;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

async fn admin_token() -> laravel::Result<String> {
    let admin = User::factory().admin().create().await?;
    let (_, plain) = AccessToken::issue(&admin, "Claude Code").await?;

    Ok(plain)
}

async fn rpc(app: &Application, token: &str, method: &str, params: serde_json::Value) -> TestResponse {
    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .header("sec-fetch-site", "cross-site")
        .json(json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }))
        .await
}

/// The text a tool answered, and whether it marked the answer an error.
async fn tool(app: &Application, token: &str, name: &str, arguments: serde_json::Value) -> (String, bool) {
    let response = rpc(
        app,
        token,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
    .await;
    response.assert_ok();
    let result = &response.json()["result"];

    (
        result["content"][0]["text"].as_str().expect("a text block").to_owned(),
        result["isError"].as_bool().expect("an error flag"),
    )
}

#[laravel::test]
async fn the_endpoint_refuses_an_invalid_token_a_non_admin_and_a_foreign_origin(
    app: Application,
) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let (_, customer_token) = AccessToken::issue(&customer, "not mine to have").await?;
    let token = admin_token().await?;

    rpc(&app, "vnx_unknown", "tools/list", json!({}))
        .await
        .assert_unauthorized();
    app.post("/api/mcp")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .assert_unauthorized();
    rpc(&app, &customer_token, "tools/list", json!({}))
        .await
        .assert_forbidden();

    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .header("origin", "https://evil.example")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .assert_forbidden();
    app.post("/api/mcp")
        .header("origin", "https://evil.example")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .assert_forbidden();
    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .header("origin", laravel::config().app.url.trim_end_matches('/'))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_client_initializes_and_lists_three_tools(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    rpc(
        &app,
        &token,
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    )
    .await
    .assert_ok()
    .assert_header_contains("cache-control", "no-store")
    .assert_json(json!({
        "jsonrpc": "2.0",
        "id": 7,
        "result": {
            "protocolVersion": "2025-06-18",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "voenix-admin" },
        },
    }));

    app.post("/api/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await
        .assert_status(202);

    let tools = rpc(&app, &token, "tools/list", json!({})).await.json();
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("a tool list")
        .iter()
        .map(|tool| tool["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(names, ["admin_endpoints", "admin_read", "admin_write"]);
    assert_eq!(tools["result"]["tools"][2]["annotations"]["destructiveHint"], true);

    rpc(&app, &token, "resources/list", json!({}))
        .await
        .assert_json(json!({ "error": { "code": -32601 } }));

    Ok(())
}

/// A 2026-07-28 client probes with `server/discover` and falls back to `initialize` on any JSON-RPC
/// error; there it accepts the newest 2025 revision.
#[laravel::test]
async fn a_2026_client_falls_back_to_the_2025_handshake(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    rpc(&app, &token, "server/discover", json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "error": { "code": -32601 } }));
    rpc(
        &app,
        &token,
        "initialize",
        json!({ "protocolVersion": "2026-07-28", "capabilities": {} }),
    )
    .await
    .assert_json(json!({ "result": { "protocolVersion": "2025-11-25" } }));

    Ok(())
}

#[laravel::test]
async fn the_endpoint_list_is_exactly_the_routes_a_token_opens(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    let opened: BTreeSet<(String, String)> = app
        .routes()
        .iter()
        .filter(|route| {
            route
                .middleware
                .iter()
                .any(|name| name.ends_with("::authenticate_admin"))
        })
        .map(|route| {
            let methods: Vec<&str> = route
                .methods
                .iter()
                .map(String::as_str)
                .filter(|method| *method != "HEAD")
                .collect();
            (methods.join("|"), route.uri.clone())
        })
        .collect();
    let listed: BTreeSet<(String, String)> = ENDPOINTS
        .iter()
        .map(|(method, path, _)| ((*method).to_owned(), (*path).to_owned()))
        .collect();
    assert_eq!(listed, opened);

    let (lines, is_error) = tool(&app, &token, "admin_endpoints", json!({ "path": "/admin/countries" })).await;
    assert!(!is_error);
    assert_eq!(
        lines,
        "GET /admin/countries\nPOST /admin/countries json\nDELETE /admin/countries/{country}\nPUT|PATCH /admin/countries/{country} json"
    );
    for locked in [
        "/admin/orders",
        "/admin/production",
        "/admin/access-tokens",
        "/admin/supplier-logins",
        "/admin/magic-coin",
        "/admin/background-removals",
        "/admin/print-images",
    ] {
        assert!(
            !listed.iter().any(|(_, path)| path.starts_with(locked)),
            "{locked} is listed"
        );
    }

    Ok(())
}

#[laravel::test]
async fn admin_read_answers_the_country_list(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    let (text, is_error) = tool(&app, &token, "admin_read", json!({ "path": "/admin/countries" })).await;

    assert!(!is_error, "{text}");
    let (status, body) = text.split_once('\n').expect("a status line and a body");
    assert_eq!(status, "HTTP 200");
    let page: serde_json::Value = serde_json::from_str(body)?;
    assert_eq!(page["component"], "Admin/Countries/Index");
    let codes: Vec<&str> = page["props"]["countries"]
        .as_array()
        .expect("the countries")
        .iter()
        .map(|country| country["code"].as_str().expect("a code"))
        .collect();
    assert_eq!(codes, ["AT", "BE", "DE", "ES", "FR", "IT", "NL", "SE"]);

    Ok(())
}

#[laravel::test]
async fn admin_read_passes_the_query_string_to_the_page(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    let (text, is_error) = tool(
        &app,
        &token,
        "admin_read",
        json!({ "path": "/admin/operations?resolved=true" }),
    )
    .await;

    assert!(!is_error, "{text}");
    let (_, body) = text.split_once('\n').expect("a status line and a body");
    let page: serde_json::Value = serde_json::from_str(body)?;
    assert_eq!(page["props"]["resolved"], true);

    Ok(())
}

#[laravel::test]
async fn admin_write_creates_a_country_and_answers_the_errors_of_a_bad_one(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;

    let (text, is_error) = tool(
        &app,
        &token,
        "admin_write",
        json!({
            "method": "POST",
            "path": "/admin/countries",
            "body": { "name": "Denmark", "code": "dk", "shipping_cost_cents": 690 },
        }),
    )
    .await;
    assert!(!is_error, "{text}");
    assert!(text.starts_with("HTTP 302\nLocation: "), "{text}");
    assert!(text.ends_with("/admin/countries"), "{text}");
    let denmark = Country::shipping_to("DK").await?.expect("Denmark was created");
    assert_eq!(denmark.shipping_cost_cents, 690);

    let (text, is_error) = tool(
        &app,
        &token,
        "admin_write",
        json!({ "method": "POST", "path": "/admin/countries", "body": { "name": "", "code": "DEN" } }),
    )
    .await;
    assert!(is_error);
    assert!(text.starts_with("HTTP 422\n"), "{text}");
    for field in ["name", "code", "shipping_cost_cents"] {
        assert!(text.contains(&format!("\"{field}\"")), "{text}");
    }

    Ok(())
}

#[laravel::test]
async fn admin_write_updates_a_country_read_from_the_page_and_rejects_a_negative_cost(
    app: Application,
) -> laravel::Result<()> {
    let token = admin_token().await?;
    let (text, failed) = tool(&app, &token, "admin_read", json!({ "path": "/admin/countries" })).await;
    assert!(!failed, "{text}");
    let page: serde_json::Value = serde_json::from_str(text.strip_prefix("HTTP 200\n").unwrap())?;
    let country = &page["props"]["countries"][0];
    let id = country["id"].as_i64().unwrap();
    let mut change = json!({
        "method": "PUT",
        "path": format!("/admin/countries/{id}"),
        "body": {
            "name": country["name"],
            "code": country["code"],
            "shipping_cost_cents": 875,
            "free_shipping_threshold_cents": country["free_shipping_threshold_cents"],
        },
    });

    let (saved, failed) = tool(&app, &token, "admin_write", change.clone()).await;
    assert!(!failed && saved.starts_with("HTTP 302\nLocation: "), "{saved}");
    assert_eq!(Country::find_or_fail(id).await?.shipping_cost_cents, 875);

    change["body"]["shipping_cost_cents"] = json!(-1);
    let (error, failed) = tool(&app, &token, "admin_write", change).await;
    assert!(failed && error.starts_with("HTTP 422\n"), "{error}");
    assert!(error.contains("\"shipping_cost_cents\""), "{error}");
    assert_eq!(Country::find_or_fail(id).await?.shipping_cost_cents, 875);

    Ok(())
}

#[laravel::test]
async fn the_supplier_list_keeps_logins_for_admin_sessions_only(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let supplier = Supplier::factory().create().await?;
    let login = User::factory().supplier_login(supplier.id).create().await?;

    let (text, failed) = tool(&app, &token, "admin_read", json!({ "path": "/admin/suppliers" })).await;
    assert!(!failed, "{text}");
    let page: serde_json::Value = serde_json::from_str(text.strip_prefix("HTTP 200\n").unwrap())?;
    let listed = &page["props"]["suppliers"][0];
    assert_eq!(listed["id"], supplier.id);
    assert!(listed.get("logins").is_none());
    assert!(!text.contains(&login.email));

    app.get("/admin/suppliers")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_inertia()
        .missing("suppliers.0.logins");
    app.get("/admin/suppliers")
        .acting_as(&User::factory().admin().create().await?)
        .await
        .assert_inertia()
        .equals("suppliers.0.logins.0.email", login.email);

    Ok(())
}

#[laravel::test]
async fn the_tools_reach_no_locked_route_and_no_path_outside_the_admin(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let order = Order::factory().create().await?;
    let supplier = Supplier::factory().create().await?;

    for path in [
        "/admin/orders",
        &format!("/admin/orders/{}", order.id),
        &format!("/admin/orders/{}/production-pdfs/{}", order.id, supplier.id),
        "/admin/production-destinations",
        "/admin/access-tokens",
        "/admin/magic-coin-requests",
    ] {
        let (text, is_error) = tool(&app, &token, "admin_read", json!({ "path": path })).await;
        assert!(is_error);
        assert!(text.starts_with("HTTP 401"), "{path}: {text}");
    }
    let (text, _) = tool(
        &app,
        &token,
        "admin_write",
        json!({ "method": "POST", "path": "/admin/access-tokens", "body": { "name": "another" } }),
    )
    .await;
    assert!(text.starts_with("HTTP 401"), "{text}");
    app.assert_database_count("access_tokens", 1).await;

    let (text, failed) = tool(
        &app,
        &token,
        "admin_write",
        json!({
            "method": "POST",
            "path": format!("/admin/suppliers/{}/logins", supplier.id),
            "body": { "email": "jobs@example.com" },
        }),
    )
    .await;
    assert!(failed && text.starts_with("HTTP 401"), "{text}");
    app.assert_database_missing("users", json!({ "email": "jobs@example.com" }))
        .await;

    for path in [
        "/profile",
        "/admin/../profile",
        "/admin/./../profile",
        "//evil.example/admin/countries",
        "https://evil.example/admin/",
        "admin/countries",
    ] {
        let (text, is_error) = tool(&app, &token, "admin_read", json!({ "path": path })).await;
        assert!(is_error);
        assert!(text.starts_with("Refused: "), "{path}: {text}");
    }

    rpc(
        &app,
        &token,
        "tools/call",
        json!({ "name": "admin_write", "arguments": { "method": "GET", "path": "/admin/countries" } }),
    )
    .await
    .assert_json(json!({ "error": { "code": -32602 } }));

    Ok(())
}
