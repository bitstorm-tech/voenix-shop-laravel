use app::models::{
    Price, ProductionDestination, SpodAppearance, SpodArticle, SpodImage, SpodImageRole, SpodSizeMeasurement,
    SpodVariant, Supplier, User, Vat,
};
use laravel::http::client::{self, Request};
use laravel::model::create;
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
fn preview(variant_a: bool) -> Vec<u8> {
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
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, edge, edge);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&rgba).unwrap();
    writer.finish().unwrap();
    bytes
}

fn image(bytes: Vec<u8>) -> client::FakeResponse {
    client::response().header("content-type", "image/png").body(bytes)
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
    let preview_a = preview(true);
    let preview_b = preview(false);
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
        .with("image.test/preview-a,mediaType=png", image(preview_a))
        .with("image.test/preview-b,mediaType=png", image(preview_b))
        .with("image.test/*", image(b"picture".to_vec()))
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
