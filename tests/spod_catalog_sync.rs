use app::models::{
    Price, ProductionDestination, SpodAppearance, SpodArticle, SpodEnvironment, SpodImage, SpodImageRole,
    SpodSizeMeasurement, SpodVariant, Supplier, User, Vat, sha256_hex,
};
use app::support::spod::client::SpodApi;
use app::support::spod::sync::{self, SyncLists, SyncPhase, SyncProgress, SyncState, SyncStatus};
use laravel::http::client::{self, Request};
use laravel::model::create;
use laravel::rate_limit::{self, Limit};
use laravel::storage;
use laravel::testing::prelude::*;

const API: &str = "rest.spod-staging.com";
const RULER_WIDTHS: [u32; 9] = [1, 1, 2, 2, 2, 1, 1, 2, 1];

fn ruler_positive(t: f64) -> bool {
    let mut accumulated = 0;
    for (index, width) in RULER_WIDTHS.iter().enumerate() {
        accumulated += width;
        if t * 13.0 < f64::from(accumulated) || index == RULER_WIDTHS.len() - 1 {
            return index % 2 == 1;
        }
    }
    false
}

/// What the partner renders for one design of the calibration pair: the design in a 195 × 260 px
/// frame at (100, 80) on a grey 400 × 400 mockup.
fn preview(variant_a: bool, format: image::ImageFormat) -> client::FakeResponse {
    let edge = 400;
    let mut rgba = Vec::new();
    for y in 0..edge {
        for x in 0..edge {
            let u = (f64::from(x) + 0.5 - 100.0) / 195.0;
            let v = (f64::from(y) + 0.5 - 80.0) / 260.0;
            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                let on = |positive: bool| if positive == variant_a { 230 } else { 20 };
                rgba.extend([
                    if variant_a { 20 } else { 230 },
                    on(ruler_positive(u)),
                    on(ruler_positive(v)),
                    255,
                ]);
            } else {
                rgba.extend([128, 128, 128, 255]);
            }
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_raw(edge, edge, rgba)
        .unwrap()
        .write_to(&mut bytes, format)
        .unwrap();
    client::response()
        .header("content-type", format.to_mime_type())
        .body(bytes.into_inner())
}

fn image() -> client::FakeResponse {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 0, 0]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    client::response()
        .header("content-type", "image/png")
        .body(bytes.into_inner())
}

fn article(id: &str, title: &str) -> serde_json::Value {
    json!({
        "id": id,
        "title": title,
        "description": "A soft shirt",
        "variants": [
            { "id": format!("{id}-m"), "productTypeId": 812, "productTypeName": "Men's T-Shirt", "appearanceId": 2,
              "appearanceName": "Black", "appearanceColorValue": "#000", "sizeId": 3, "sizeName": "M",
              "sku": "SKU-M", "b2bPrice": 9.5 },
            { "id": format!("{id}-l"), "productTypeId": 812, "productTypeName": "Men's T-Shirt", "appearanceId": 2,
              "appearanceName": "Black", "appearanceColorValue": "#000", "sizeId": 4, "sizeName": "L",
              "sku": "SKU-L", "b2bPrice": 10.25 },
        ],
        "images": [
            { "id": format!("{id}-front"), "productId": 77, "appearanceId": 2, "perspective": "FRONT",
              "imageUrl": "https://image.test/products/lookupId/front" },
        ],
    })
}

/// The partner's staging installation with one catalog page, and its image CDN.
fn spreadconnect(listing: serde_json::Value) -> client::HttpFake {
    spreadconnect_rendering(listing, image::ImageFormat::Png)
}

/// The same, with the previews in `format` whatever the shop asked for.
fn spreadconnect_rendering(listing: serde_json::Value, format: image::ImageFormat) -> client::HttpFake {
    client::fake()
        .with(&format!("{API}/articles*"), listing)
        .with(
            &format!("{API}/productTypes/812/size-chart"),
            json!({
                "sizeImageUrl": "https://image.test/size-chart",
                "sizes": [{ "sizeId": 3, "name": "M", "measurements": [{ "name": "A", "valueMm": 510 }] }],
            }),
        )
        .with(
            &format!("{API}/productTypes/812/views"),
            json!({ "views": [{ "id": 1, "name": "Vorne", "hotspots": [{ "name": "MEDIUM_FRONT" }],
                "images": [{ "appearanceId": "2", "image": "https://image.test/mockup-2" }] }] }),
        )
        .with(&format!("{API}/productTypes/812/hotspots/*"), json!({ "hotspots": [{ "name": "MEDIUM_FRONT" }] }))
        .with(&format!("{API}/productTypes/812/previews"), |request: &Request| {
            let design = request.data()["configurations"][0]["designId"].as_str().unwrap_or_default().to_owned();
            json!({ "images": [{ "url": format!("https://image.test/preview-{design}"), "viewId": "1" }] })
        })
        .with(
            &format!("{API}/productTypes/812"),
            json!({ "printType": [{ "dpi": 200 }], "printAreas": [{ "view": "FRONT", "widthMm": 300, "heightMm": 400 }] }),
        )
        .with(
            &format!("{API}/designs/upload"),
            client::sequence()
                .push(json!({ "designId": "a" }))
                .push(json!({ "designId": "b" })),
        )
        .with("image.test/preview-a,mediaType=png", preview(true, format))
        .with("image.test/preview-b,mediaType=png", preview(false, format))
        .with("image.test/*", image())
        .prevent_stray_requests()
}

async fn spod_destination() -> laravel::Result<ProductionDestination> {
    let supplier = Supplier::factory().create().await?;
    create!(ProductionDestination::factory().spod() { supplier: &supplier, secret: "token" }).await
}

#[laravel::test]
async fn a_sync_creates_the_listed_articles_with_their_measured_print_frame(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let disk = storage::fake("public")?;
    create!(Vat::factory() { is_default: true }).await?;
    let destination = spod_destination().await?;
    let http = spreadconnect(json!({ "count": 1, "items": [article("42", "Shirt")] }));

    app.post(format!(
        "/admin/production-destinations/{}/spod-catalog-sync",
        destination.id
    ))
    .acting_as(&admin)
    .follow_redirects()
    .await
    .assert_inertia()
    .component("Admin/ProductionDestinations/Index")
    .flash("toast", format!("The sync of {} was started.", destination.label))
    .equals(
        &format!("spod_syncs.{}.progress", destination.id),
        serde_json::Value::Null,
    )
    .equals(&format!("spod_syncs.{}.report.status", destination.id), "COMPLETED")
    .equals(&format!("spod_syncs.{}.report.environment", destination.id), "STAGING")
    .has_count(&format!("spod_syncs.{}.report.created", destination.id), 1);

    http.assert_sent(|request| {
        request.url().contains("/articles") && request.has_header("x-spod-access-token", "token")
    });
    http.assert_sent(|request| request.url() == "https://image.test/products/77/front");
    let article = SpodArticle::query()
        .filter(SpodArticle::spreadconnect_article_id.eq("42"))
        .first()
        .await?
        .unwrap();
    assert_eq!(article.name, "Shirt");
    assert!(!article.active);
    assert_eq!(article.supplier_id, destination.supplier_id);
    assert_eq!(article.hotspot.as_deref(), Some("MEDIUM_FRONT"));
    let frame = article.print_frame().unwrap();
    assert_eq!(frame.left_pct, "25.00".parse()?);
    assert_eq!(frame.top_pct, "20.00".parse()?);
    assert_eq!(frame.width_pct, "48.75".parse()?);
    assert_eq!(frame.height_pct, "65.00".parse()?);
    assert_eq!(article.print_mask, None);
    let price = Price::find_or_fail(article.price_id.unwrap()).await?;
    assert_eq!(price.purchase_price_input_cents, 1025);
    assert_eq!(price.sales_total_input_cents, 0);

    let appearance = SpodAppearance::query()
        .filter(SpodAppearance::spod_article_id.eq(article.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(appearance.color_hex, "#000000");
    let variants = SpodVariant::query()
        .filter(SpodVariant::spod_article_id.eq(article.id))
        .order_by(SpodVariant::id)
        .get()
        .await?;
    assert_eq!(variants.len(), 2);
    assert!(variants.iter().all(|variant| variant.active));
    assert!(variants[0].is_default);
    let images = SpodImage::query()
        .filter(SpodImage::spod_appearance_id.eq(appearance.id))
        .get()
        .await?;
    for image in &images {
        let folder = match image.role {
            SpodImageRole::Listing => SpodArticle::LISTING_IMAGE_FOLDER,
            SpodImageRole::Mockup => SpodArticle::MOCKUP_FOLDER,
        };
        disk.assert_exists(&format!("{folder}/{}", image.filename)).await;
    }
    assert_eq!(images.len(), 2);
    disk.assert_exists(&format!(
        "spod-size-charts/{}",
        article.size_chart_image_filename.unwrap()
    ))
    .await;
    app.assert_database_has(
        "spod_size_measurements",
        json!({ "spod_article_id": article.id, "size_id": 3, "name": "A" }),
    )
    .await;
    assert_eq!(
        SpodSizeMeasurement::query().count().await?,
        1,
        "a size the article does not sell has no measurements"
    );

    Ok(())
}

#[laravel::test]
async fn a_preview_is_measured_whatever_format_the_partner_renders_it_in(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    create!(Vat::factory() { is_default: true }).await?;
    let destination = spod_destination().await?;
    let _http = spreadconnect_rendering(
        json!({ "count": 1, "items": [article("42", "Shirt")] }),
        image::ImageFormat::WebP,
    );

    app.post(format!(
        "/admin/production-destinations/{}/spod-catalog-sync",
        destination.id
    ))
    .acting_as(&admin)
    .await
    .assert_redirect();

    let article = SpodArticle::query().first().await?.unwrap();
    assert_eq!(article.print_frame().unwrap().width_pct, "48.75".parse()?);

    Ok(())
}

#[laravel::test]
async fn a_repeated_sync_reuses_what_it_has_and_deactivates_what_is_gone(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    create!(Vat::factory() { is_default: true }).await?;
    let destination = spod_destination().await?;
    let sync = format!("/admin/production-destinations/{}/spod-catalog-sync", destination.id);
    let first = spreadconnect(json!({ "count": 1, "items": [article("42", "Shirt")] }));
    app.post(&sync).acting_as(&admin).await.assert_redirect();
    drop(first);

    let again = spreadconnect(json!({ "count": 1, "items": [article("42", "Shirt")] }));
    app.post(&sync)
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .has_count(&format!("spod_syncs.{}.report.unchanged", destination.id), 1);
    again.assert_not_sent(|request| request.url().contains("image.test/products"));
    drop(again);

    let _gone = spreadconnect(json!({ "count": 0, "items": [] }));
    app.post(&sync)
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .has_count(&format!("spod_syncs.{}.report.deactivated", destination.id), 1);
    let article = SpodArticle::query().first().await?.unwrap();
    assert!(article.missing_since.is_some());
    assert!(
        !SpodVariant::query()
            .filter(SpodVariant::active.eq(true))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn an_unreadable_listing_fails_the_run_without_writing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let destination = spod_destination().await?;
    let _http = client::fake()
        .with(&format!("{API}/articles*"), 429)
        .prevent_stray_requests();

    app.post(format!(
        "/admin/production-destinations/{}/spod-catalog-sync",
        destination.id
    ))
    .acting_as(&admin)
    .follow_redirects()
    .await
    .assert_inertia()
    .equals(&format!("spod_syncs.{}.report.status", destination.id), "FAILED")
    .equals(&format!("spod_syncs.{}.report.failure", destination.id), "RATE_LIMITED");

    assert_eq!(SpodArticle::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_an_idle_spreadconnect_destination_is_synced(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let sftp = ProductionDestination::factory().create().await?;
    let destination = spod_destination().await?;
    let http = client::fake();
    let lock = laravel::cache::lock(&format!("spod-catalog-sync-lock:{}", destination.id), 1.minutes())?;
    assert!(lock.acquire().await?);

    app.post(format!("/admin/production-destinations/{}/spod-catalog-sync", sftp.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Only Spreadconnect destinations can be synced.");
    app.post(format!(
        "/admin/production-destinations/{}/spod-catalog-sync",
        destination.id
    ))
    .acting_as(&admin)
    .follow_redirects()
    .await
    .assert_inertia()
    .flash("toast", "A sync is already running for this destination.");

    http.assert_nothing_sent();

    Ok(())
}

fn app_with_pacing() -> Application {
    app::testing::configure()
        .with_env("SPOD_REQUEST_INTERVAL_MS", "300")
        .create()
}

#[laravel::test(app = app_with_pacing)]
async fn a_call_waits_for_the_slot_another_process_took_on_the_same_account(_app: Application) -> laravel::Result<()> {
    let destination = spod_destination().await?;
    let _http = client::fake()
        .with(&format!("{API}/articles*"), json!({ "count": 0, "items": [] }))
        .prevent_stray_requests();
    let account = format!("spod-api:{}", sha256_hex(b"token"));
    assert!(
        rate_limit::attempt(&account, Limit::per(1, 300.milliseconds()))
            .await?
            .is_ok()
    );

    let started = std::time::Instant::now();
    SpodApi::of(&destination, destination.environment.unwrap())
        .articles(1, 0)
        .await
        .unwrap();

    assert!(started.elapsed() >= std::time::Duration::from_millis(250));

    Ok(())
}

/// A run one article into a listing of three.
fn started() -> SyncState {
    SyncState {
        progress: Some(SyncProgress {
            environment: Some(SpodEnvironment::Production),
            phase: SyncPhase::Articles,
            started_at: laravel::now().into(),
            fetched_articles: 3,
            processed_articles: 1,
            current_article: Some("Shirt".to_owned()),
            lists: SyncLists::default(),
        }),
        report: None,
    }
}

#[laravel::test]
async fn progress_without_a_held_lock_shows_as_a_stopped_run(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let destination = spod_destination().await?;
    laravel::cache::put(&format!("spod-catalog-sync:{}", destination.id), &started(), 1.hours()).await?;
    let lock = laravel::cache::lock(&format!("spod-catalog-sync-lock:{}", destination.id), 1.minutes())?;
    assert!(lock.acquire().await?);

    app.get("/admin/production-destinations")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals(&format!("spod_syncs.{}.progress.processed_articles", destination.id), 1);

    lock.release().await?;
    app.get("/admin/production-destinations")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals(
            &format!("spod_syncs.{}.progress", destination.id),
            serde_json::Value::Null,
        )
        .equals(&format!("spod_syncs.{}.report.status", destination.id), "STOPPED")
        .equals(
            &format!("spod_syncs.{}.report.environment", destination.id),
            "PRODUCTION",
        )
        .equals(&format!("spod_syncs.{}.report.fetched_articles", destination.id), 3);

    Ok(())
}

#[laravel::test]
async fn a_run_that_breaks_releases_its_lock_and_shows_as_stopped(_app: Application) -> laravel::Result<()> {
    let gone = 404;
    let lock = laravel::cache::lock(&format!("spod-catalog-sync-lock:{gone}"), 1.minutes())?;
    assert!(lock.acquire().await?);
    laravel::cache::put(&format!("spod-catalog-sync:{gone}"), &started(), 1.hours()).await?;

    assert!(sync::run(gone, lock.owner()).await.is_err());

    let state = sync::state(gone).await?;
    assert!(state.progress.is_none());
    assert_eq!(state.report.unwrap().status, SyncStatus::Stopped);

    Ok(())
}

#[laravel::test]
async fn a_queued_run_whose_lock_expired_does_not_run_beside_a_newer_one(_app: Application) -> laravel::Result<()> {
    let destination = spod_destination().await?;
    let http = client::fake();
    let lock = laravel::cache::lock(&format!("spod-catalog-sync-lock:{}", destination.id), 1.minutes())?;
    assert!(lock.acquire().await?);
    lock.force_release().await?;

    assert!(sync::run(destination.id, lock.owner()).await.is_err());

    http.assert_nothing_sent();

    Ok(())
}
