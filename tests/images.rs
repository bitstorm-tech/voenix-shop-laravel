use std::time::Duration;

use app::models::{CartItem, MagicCoinBalance, MagicCoinOwner, Mug, MugVariant, Price, PrintImage, Prompt, User};
use app::support::images::CACHE_DISK;
use laravel::http::client::{self, Attachment};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 30, 30, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

/// A 4 × 2 JPEG whose EXIF orientation says "turn 90° clockwise to view".
fn sideways_jpeg() -> Vec<u8> {
    let image = image::RgbImage::from_pixel(4, 2, image::Rgb([30, 200, 30]));
    let mut jpeg = std::io::Cursor::new(Vec::new());
    image.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
    let jpeg = jpeg.into_inner();

    let mut exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0".to_vec();
    exif.extend_from_slice(&[0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0]);
    let mut bytes = jpeg[..2].to_vec();
    bytes.extend_from_slice(&[0xFF, 0xE1]);
    bytes.extend_from_slice(&u16::try_from(exif.len() + 2).unwrap().to_be_bytes());
    bytes.extend_from_slice(&exif);
    bytes.extend_from_slice(&jpeg[2..]);
    bytes
}

/// 7000 × 6000 one-bit pixels: 42 megapixels in a small file.
fn huge_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 7000, 6000);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::One);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&vec![0; 875 * 6000]).unwrap();
    writer.finish().unwrap();
    bytes
}

/// 2048 × 2048 pixels of noise: a PNG over 10 MiB that PNG cannot shrink.
fn noisy_png() -> Vec<u8> {
    let mut state = 0x2545_f491_u32;
    let noise = image::RgbImage::from_fn(2048, 2048, |_, _| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let [r, g, b, _] = state.to_le_bytes();
        image::Rgb([r, g, b])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    noise.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn decoded(bytes: &[u8]) -> image::DynamicImage {
    image::load_from_memory(bytes).unwrap()
}

async fn mug_variant_on_sale() -> laravel::Result<MugVariant> {
    let price = create!(Price::factory() { sales_total_input_cents: 1990 }).await?;
    let mug = create!(Mug::factory().complete() { active: true, price_id: price.id }).await?;

    create!(MugVariant::factory() { mug: &mug, name: "White" }).await
}

async fn add_to_cart(app: &Application, image: Attachment) -> laravel::testing::TestResponse {
    let variant = mug_variant_on_sale().await.unwrap();
    app.post("/cart/items")
        .attach("image", image)
        .form([
            ("article_type", "MUG".to_owned()),
            ("article_id", variant.mug_id.to_string()),
            ("variant_id", variant.id.to_string()),
            ("quantity", "1".to_owned()),
        ])
        .await
}

#[laravel::test]
async fn an_upload_is_stored_upright_as_webp(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;

    add_to_cart(&app, Attachment::from_data(sideways_jpeg(), "photo.jpg"))
        .await
        .assert_redirect_to("/cart");

    let image = PrintImage::query().first().await?.ok_or_else(|| laravel::abort(404))?;
    assert!(image.filename.ends_with(".webp"));
    let stored = decoded(&disk.get(&image.path()).await?);
    assert_eq!((stored.width(), stored.height()), (2, 4));

    Ok(())
}

#[laravel::test]
async fn the_cart_keeps_a_full_size_webp_from_the_editor_and_the_admin_can_preview_it(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let cache = storage::fake(CACHE_DISK)?;
    let pixels = image::RgbImage::from_pixel(3000, 4000, image::Rgb([200, 30, 30]));
    let design = webp::Encoder::from_rgb(&pixels, 3000, 4000).encode(92.0);

    add_to_cart(&app, Attachment::from_data(design.to_vec(), "design.webp"))
        .await
        .assert_redirect_to("/cart");

    let item = CartItem::query().first().await?.ok_or_else(|| laravel::abort(404))?;
    let image = PrintImage::find_or_fail(item.print_image_id).await?;
    let admin = User::factory().admin().create().await?;
    app.get(format!("/admin/print-images/400/{}", image.filename))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp");
    let preview = decoded(&cache.get(&format!("private/400/{}", image.path())).await?);
    assert_eq!((preview.width(), preview.height()), (400, 534));

    let stored = decoded(&disk.get(&image.path()).await?);
    assert_eq!((stored.width(), stored.height()), (3000, 4000));

    Ok(())
}

#[laravel::test]
async fn broken_oversized_and_misdeclared_images_are_refused(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let whole = png(64, 64);

    for refused in [
        Attachment::from_data(whole[..whole.len() / 2].to_vec(), "design.png"),
        Attachment::from_data(huge_png(), "design.png"),
        Attachment::from_data(whole.clone(), "design.png").mime("image/jpeg"),
        Attachment::from_data(b"GIF89a".to_vec(), "design.gif"),
    ] {
        add_to_cart(&app, refused).await.assert_invalid(&["image"]);
    }
    app.assert_database_count("print_images", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_upload_up_to_thirty_megabytes_is_a_field_error(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;

    add_to_cart(&app, Attachment::from_data(vec![0; 29_000_000], "design.png"))
        .await
        .assert_invalid(&["image"]);
    add_to_cart(&app, Attachment::from_data(vec![0; 30_000_001], "design.png"))
        .await
        .assert_status(413);

    Ok(())
}

#[laravel::test]
async fn a_refused_image_costs_no_coin(app: Application) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests();
    let customer = User::factory().create().await?;
    create!(MagicCoinBalance {
        user_id: customer.id,
        balance: 3
    })
    .await?;
    let mug = Mug::factory().create().await?;
    let prompt = Prompt::factory().create().await?;
    let truncated = png(64, 64)[..100].to_vec();

    app.post("/generated-images")
        .acting_as(&customer)
        .attach("image", Attachment::from_data(truncated, "dog.png"))
        .form([
            ("prompt_id", prompt.id.to_string()),
            ("article_type", "MUG".to_owned()),
            ("article_id", mug.id.to_string()),
        ])
        .await
        .assert_invalid(&["image"]);

    assert_eq!(MagicCoinBalance::of(&MagicCoinOwner::User(customer.id)).await?, 3);
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_public_image_comes_in_the_requested_width(app: Application) -> laravel::Result<()> {
    let public = storage::fake("public")?;
    let cache = storage::fake(CACHE_DISK)?;
    public.put("prompt-example-images/a.png", png(40, 20)).await?;

    app.get("/api/images/80/prompt-example-images/a.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "public, max-age=86400")
        .assert_header_missing("set-cookie");
    let resized = decoded(&cache.get("public/80/prompt-example-images/a.png").await?);
    assert_eq!((resized.width(), resized.height()), (80, 40));

    app.get("/api/images/123/prompt-example-images/a.png")
        .await
        .assert_status(400);
    assert!(!cache.exists("public/400/prompt-example-images/a.png").await?);

    Ok(())
}

#[laravel::test]
async fn an_original_over_ten_mib_is_still_resized(app: Application) -> laravel::Result<()> {
    let public = storage::fake("public")?;
    let cache = storage::fake(CACHE_DISK)?;
    let original = noisy_png();
    assert!(original.len() > 10 * 1024 * 1024);
    public.put("big.png", original).await?;

    app.get("/api/images/200/big.png").await.assert_ok();
    assert_eq!(decoded(&cache.get("public/200/big.png").await?).width(), 200);

    Ok(())
}

#[laravel::test]
async fn a_resized_copy_serves_until_the_original_is_newer(app: Application) -> laravel::Result<()> {
    let public = storage::fake("public")?;
    let cache = storage::fake(CACHE_DISK)?;
    public.put("a.png", png(40, 20)).await?;
    tokio::time::sleep(Duration::from_millis(20)).await;
    cache.put("public/200/a.png", "cached copy").await?;

    let reused = app.get("/api/images/200/a.png").await;
    reused.assert_ok();
    assert_eq!(reused.text(), "cached copy");

    tokio::time::sleep(Duration::from_millis(20)).await;
    public.put("a.png", png(10, 10)).await?;
    app.get("/api/images/200/a.png").await.assert_ok();
    let derived = decoded(&cache.get("public/200/a.png").await?);
    assert_eq!((derived.width(), derived.height()), (200, 200));

    Ok(())
}

#[laravel::test]
async fn a_missing_original_is_not_found_even_with_a_cached_copy(app: Application) -> laravel::Result<()> {
    let _public = storage::fake("public")?;
    let cache = storage::fake(CACHE_DISK)?;
    cache.put("public/400/gone.png", png(4, 4)).await?;

    app.get("/api/images/400/gone.png").await.assert_not_found();
    app.get("/api/images/400/../.env").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_matching_etag_answers_not_modified(app: Application) -> laravel::Result<()> {
    let public = storage::fake("public")?;
    let _cache = storage::fake(CACHE_DISK)?;
    public.put("a.webp", png(8, 8)).await?;

    let first = app.get("/api/images/80/a.webp").await;
    first.assert_ok().assert_header_present("last-modified");
    let etag = first.header("etag").expect("an ETag").to_owned();

    app.get("/api/images/80/a.webp")
        .header("if-none-match", &etag)
        .await
        .assert_status(304)
        .assert_header("etag", &etag);
    app.get("/api/images/80/a.webp")
        .header("if-none-match", "\"other\"")
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn print_images_are_shown_to_their_owner_and_admins_only(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _cache = storage::fake(CACHE_DISK)?;
    let owner = User::factory().create().await?;
    let image = create!(PrintImage::factory() { user_id: owner.id }).await?;
    disk.put(&image.path(), png(8, 8)).await?;

    app.get(format!("/print-images/400/{}", image.id))
        .await
        .assert_not_found();
    app.get(format!("/print-images/400/{}", image.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_header("cache-control", "private, max-age=3600");

    let admin = User::factory().admin().create().await?;
    app.get(format!("/admin/print-images/400/{}", image.filename))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/");
    app.get(format!("/admin/print-images/400/{}", image.filename))
        .acting_as(&admin)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn week_old_unreferenced_images_are_listed_and_deleted(app: Application) -> laravel::Result<()> {
    let public = storage::fake("public")?;
    let private = storage::fake("local")?;
    let cache = storage::fake(CACHE_DISK)?;
    let admin = User::factory().admin().create().await?;
    create!(Prompt::factory() { example_image_filename: "used.webp" }).await?;
    public.put("prompt-example-images/used.webp", "x").await?;
    public.put("prompt-example-images/unused.webp", "x").await?;
    public.put("notes.txt", "x").await?;
    let in_cart = CartItem::factory().create().await?;
    let in_use = PrintImage::find_or_fail(in_cart.print_image_id).await?;
    let abandoned = PrintImage::factory().create().await?;
    private.put(&in_use.path(), "x").await?;
    private.put(&abandoned.path(), "x").await?;
    cache.put("public/400/prompt-example-images/unused.webp", "x").await?;

    app.get("/admin/orphan-images")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/OrphanImages/Index")
        .has_count("orphans", 0);

    app.travel(8.days());
    app.get("/admin/orphan-images")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("orphans", 2);

    app.delete("/admin/orphan-images")
        .acting_as(&admin)
        .json(json!({ "images": [
            { "visibility": "public", "path": "prompt-example-images/unused.webp" },
            { "visibility": "public", "path": "prompt-example-images/used.webp" },
            { "visibility": "private", "path": abandoned.path() },
            { "visibility": "private", "path": in_use.path() },
        ] }))
        .await
        .assert_redirect();

    public.assert_missing("prompt-example-images/unused.webp").await;
    cache
        .assert_missing("public/400/prompt-example-images/unused.webp")
        .await;
    private.assert_missing(&abandoned.path()).await;
    public.assert_exists("prompt-example-images/used.webp").await;
    private.assert_exists(&in_use.path()).await;
    assert!(PrintImage::find(abandoned.id).await?.is_none());
    assert!(PrintImage::find(in_use.id).await?.is_some());

    Ok(())
}
