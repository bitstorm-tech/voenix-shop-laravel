use app::models::Country;
use laravel::http::{Method, client};
use laravel::model::create;
use laravel::testing::prelude::*;

const PRIVACY_POLICY: &str = "iubenda.com/api/privacy-policy/48736531/no-markup";
const COOKIE_POLICY: &str = "iubenda.com/api/privacy-policy/48736531/cookie-policy/no-markup";

fn policy(content: &str) -> serde_json::Value {
    json!({ "success": true, "content": content })
}

#[laravel::test]
async fn every_page_the_shop_links_to_answers(app: Application) {
    let _http = client::fake();

    for (path, component) in [
        ("/about", "Shop/About"),
        ("/faq", "Shop/Faq"),
        ("/terms", "Shop/Terms"),
        ("/shipping", "Shop/Shipping"),
        ("/returns", "Shop/Returns"),
        ("/payment", "Shop/Payment"),
        ("/imprint", "Shop/Imprint"),
        ("/privacy", "Shop/Privacy"),
    ] {
        app.get(path).await.assert_ok().assert_inertia().component(component);
    }
}

#[laravel::test]
async fn the_shipping_page_lists_every_destination_with_its_costs(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { name: "Nowhere", code: "ZZ", shipping_cost_cents: 0, free_shipping_threshold_cents: None })
        .await?;

    app.get("/shipping")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Shop/Shipping")
        .has_count("countries", 9)
        .contains(
            "countries",
            json!({
                "name": "Germany",
                "code": "DE",
                "dial_code": "+49",
                "shipping_cost_cents": 599,
                "free_shipping_threshold_cents": 5000,
            }),
        )
        .contains(
            "countries",
            json!({
                "name": "Nowhere",
                "code": "ZZ",
                "dial_code": null,
                "shipping_cost_cents": 0,
                "free_shipping_threshold_cents": null,
            }),
        );

    Ok(())
}

#[laravel::test]
async fn the_privacy_page_shows_both_policies_from_iubenda(app: Application) {
    let http = client::fake()
        .with(COOKIE_POLICY, policy("<h1>Cookie Policy</h1>"))
        .with(PRIVACY_POLICY, policy("<h1>Privacy Policy</h1>"));

    app.get("/privacy")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Shop/Privacy")
        .equals("documents.privacy_policy", "<h1>Privacy Policy</h1>")
        .equals("documents.cookie_policy", "<h1>Cookie Policy</h1>");
    app.get("/privacy").await.assert_ok();

    http.assert_sent_count(2);
}

#[laravel::test]
async fn an_iubenda_outage_keeps_the_last_copy(app: Application) {
    let _http = client::fake()
        .with(
            COOKIE_POLICY,
            client::sequence()
                .push(policy("<h1>Cookie Policy</h1>"))
                .when_empty(503),
        )
        .with(
            PRIVACY_POLICY,
            client::sequence()
                .push(policy("<h1>Privacy Policy</h1>"))
                .when_empty(client::failed_connection()),
        );
    app.get("/privacy").await.assert_ok();

    app.travel(2.hours());

    for _ in 0..2 {
        app.get("/privacy")
            .await
            .assert_ok()
            .assert_inertia()
            .equals("documents.privacy_policy", "<h1>Privacy Policy</h1>")
            .equals("documents.cookie_policy", "<h1>Cookie Policy</h1>");
    }
}

#[laravel::test]
async fn without_any_copy_the_privacy_page_says_it_could_not_load(app: Application) {
    let _http = client::fake()
        .with(COOKIE_POLICY, policy("<h1>Cookie Policy</h1>"))
        .with(PRIVACY_POLICY, json!({ "success": false }));

    app.get("/privacy")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Shop/Privacy")
        .equals("documents", serde_json::Value::Null);
}

#[laravel::test]
async fn iubenda_redirects_are_not_followed(app: Application) {
    let _http = client::fake()
        .with(COOKIE_POLICY, policy("<h1>Cookie Policy</h1>"))
        .with(
            PRIVACY_POLICY,
            client::response()
                .status(302)
                .header("location", "https://example.com/policy"),
        );

    app.get("/privacy")
        .await
        .assert_inertia()
        .equals("documents", serde_json::Value::Null);
}

#[laravel::test]
async fn legacy_wordpress_addresses_move_permanently(app: Application) {
    for (legacy, target) in [
        ("/impressum", "/imprint"),
        ("/widerruf", "/returns"),
        ("/versand", "/shipping"),
        ("/zahlung", "/payment"),
        ("/faq/", "/faq"),
        ("/ueber-uns", "/about"),
        ("/tassenuebersicht", "/"),
        ("/firmenkunden", "/about"),
        ("/pdf/agbs.pdf", "/terms"),
        ("/Impressum/", "/imprint"),
        ("/VERSAND", "/shipping"),
        ("/ueber-uns?utm_source=old&ref=1", "/about?utm_source=old&ref=1"),
    ] {
        app.get(legacy)
            .await
            .assert_moved_permanently()
            .assert_redirect_to(target);
    }
}

#[laravel::test]
async fn legacy_admin_and_supplier_bookmarks_move_permanently(app: Application) {
    for (legacy, target) in [
        ("/admin/coupons", "/admin/promotions"),
        ("/admin/articles/mugs", "/admin/mugs"),
        ("/admin/articles/mugs/new", "/admin/mugs/create"),
        ("/admin/articles/mugs/42/edit", "/admin/mugs/42/edit"),
        ("/admin/articles/spod", "/admin/spod-articles"),
        ("/admin/articles/spod/71/edit", "/admin/spod-articles/71/edit"),
        ("/admin/articles/categories", "/admin/article-categories"),
        ("/admin/articles/categories/new", "/admin/article-categories"),
        ("/admin/articles/categories/9", "/admin/article-categories"),
        ("/admin/prompts/categories", "/admin/prompt-categories"),
        ("/admin/prompts/slots", "/admin/prompt-slots"),
        ("/admin/prompts/new", "/admin/prompts/create"),
        ("/admin/logistics", "/admin/production-jobs"),
        ("/admin/logistics/destinations", "/admin/production-destinations"),
        ("/admin/logistics/spod-simulation", "/admin/spod-simulations"),
        ("/admin/magic-coins", "/admin/magic-coin-requests"),
        ("/admin/images/orphans", "/admin/orphan-images"),
        ("/admin/suppliers/new", "/admin/suppliers"),
        ("/admin/suppliers/37", "/admin/suppliers"),
        ("/admin/vat/new", "/admin/vat"),
        ("/admin/vat/19", "/admin/vat"),
        ("/supplier/jobs", "/supplier/production-jobs"),
        (
            "/admin/articles/mugs/42/edit/?q=Red%20Cup&page=3",
            "/admin/mugs/42/edit?q=Red%20Cup&page=3",
        ),
        ("/supplier/jobs?order=11000", "/supplier/production-jobs?order=11000"),
    ] {
        app.get(legacy)
            .await
            .assert_moved_permanently()
            .assert_redirect_to(target);
    }
}

#[laravel::test]
async fn only_get_requests_to_known_shop_bookmarks_move(app: Application) {
    for method in [Method::HEAD, Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
        app.request(method, "/admin/articles/mugs/42/edit")
            .await
            .assert_not_found();
    }
    app.post("/supplier/jobs").await.assert_not_found();
    for path in [
        "/admin/articles/mugs/abc/edit",
        "/admin/articles/spod/42/edit/extra",
        "/admin/articles/categories/unknown",
        "/admin/logistics/unknown",
        "/api/admin/articles/mugs",
        "/api/supplier/jobs",
    ] {
        app.get(path).await.assert_not_found();
    }
    for path in [
        "/admin/mugs/create",
        "/admin/prompts/create",
        "/supplier/production-jobs",
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }
}

#[laravel::test]
async fn only_reads_of_legacy_addresses_move(app: Application) {
    app.post("/impressum").await.assert_not_found();
    app.get("/impressum-alt").await.assert_not_found();
    app.get("/nowhere").await.assert_not_found();
}

#[laravel::test]
async fn crawlers_find_the_robots_file_the_sitemap_and_the_icon(app: Application) {
    let _http = client::fake();
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_see("Sitemap: https://voenix.shop/sitemap.xml");
    app.get("/favicon.svg").await.assert_ok();
    let sitemap = app.get("/sitemap.xml").await.assert_ok().text().to_owned();

    let paths: Vec<&str> = sitemap
        .split("<loc>https://voenix.shop")
        .skip(1)
        .map(|rest| rest.split("</loc>").next().unwrap_or_default())
        .collect();
    assert_eq!(paths.len(), 10);
    for path in paths {
        app.get(path).await.assert_ok();
    }
}

#[laravel::test]
async fn every_page_describes_the_shop_to_search_engines_and_link_previews(app: Application) {
    app.get("/about")
        .await
        .assert_head()
        .meta(
            "description",
            "Dein Foto, von KI neu interpretiert und auf Tassen und T-Shirts gedruckt. Personalisierte Geschenke von Voenix.",
        )
        .meta("og:title", "Voenix Shop")
        .meta("og:locale", "de_DE")
        .link("icon", "/favicon.svg");
}

#[laravel::test]
async fn an_unknown_page_shows_the_error_page(app: Application) {
    app.get("/no-such-page")
        .await
        .assert_not_found()
        .assert_inertia()
        .component("Error")
        .equals("error.status", 404);
}

#[laravel::test]
async fn the_old_shops_service_worker_is_replaced_by_one_that_removes_itself(app: Application) {
    app.get("/sw.js")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "javascript")
        .assert_header_contains("cache-control", "no-cache")
        .assert_see("unregister()");
}
