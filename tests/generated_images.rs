use app::models::{
    ImageModel, MagicCoinBalance, Mug, PrintAspectRatio, Prompt, PromptSlot, PromptSlotVariant, SpodArticle, User,
};
use laravel::http::client::{self, Attachment};
use laravel::model::create;
use laravel::testing::prelude::*;

const GENERATION: &str = "fal.run/fal-ai/nano-banana-2/edit";
const RESULT_URL: &str = "https://v3.fal.media/files/result.png";

fn png() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(3, 2, image::Rgba([200, 30, 30, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn generated(url: &str) -> serde_json::Value {
    json!({ "images": [{ "url": url, "content_type": "image/png" }] })
}

fn result_image() -> client::FakeResponse {
    client::response().header("content-type", "image/png").body(png())
}

fn generation(prompt: &Prompt, article_type: &str, article_id: i64) -> [(&'static str, String); 3] {
    [
        ("prompt_id", prompt.id.to_string()),
        ("article_type", article_type.to_owned()),
        ("article_id", article_id.to_string()),
    ]
}

async fn guest_balance() -> laravel::Result<Option<i32>> {
    MagicCoinBalance::query()
        .filter(MagicCoinBalance::guest_token.is_not_null())
        .value(MagicCoinBalance::balance)
        .await
}

#[laravel::test]
async fn a_guest_generates_a_design_for_one_coin(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(GENERATION, generated(RESULT_URL))
        .with(RESULT_URL, result_image())
        .prevent_stray_requests();
    let mug = Mug::factory().create().await?;
    let prompt = create!(Prompt::factory() { prompt_text: "  Paint it as a royal portrait  " }).await?;

    let response = app
        .post("/generated-images")
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form(generation(&prompt, "MUG", mug.id))
        .await;

    response
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("cache-control", "no-store")
        .assert_cookie_present("voenix_guest");
    assert_eq!(response.text(), String::from_utf8_lossy(&png()));
    assert_eq!(guest_balance().await?, Some(MagicCoinBalance::INITIAL - 1));
    http.assert_sent(|request| {
        let body = request.data();
        request.url().contains(GENERATION)
            && body["prompt"] == "Paint it as a royal portrait"
            && body["aspect_ratio"] == "16:9"
            && body["num_images"] == 1
            && body["image_urls"][0]
                .as_str()
                .is_some_and(|uri| uri.starts_with("data:image/png;base64,"))
    });

    let again = app
        .post("/generated-images")
        .with_cookies_from(&response)
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form(generation(&prompt, "MUG", mug.id))
        .await;

    again.assert_ok();
    assert_eq!(guest_balance().await?, Some(MagicCoinBalance::INITIAL - 2));
    app.assert_database_count("magic_coin_balances", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_prompt_is_composed_with_its_slot_variants_in_slot_order(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(GENERATION, generated(RESULT_URL))
        .with(RESULT_URL, result_image());
    let first = create!(PromptSlot::factory() { position: 1 }).await?;
    let second = create!(PromptSlot::factory() { position: 2 }).await?;
    let background = create!(PromptSlotVariant::factory() { prompt_slot: &second, prompt: "in a castle" }).await?;
    let blank = create!(PromptSlotVariant::factory() { prompt_slot: &first, name: "a", prompt: "  " }).await?;
    let subject =
        create!(PromptSlotVariant::factory() { prompt_slot: &first, name: "b", prompt: "wearing a crown " }).await?;
    let prompt = create!(Prompt::factory() { prompt_text: "A royal dog" }).await?;
    prompt
        .prompt_slot_variants()
        .sync(&[background.id, blank.id, subject.id])
        .await?;
    let article = SpodArticle::factory().create().await?;

    app.post("/generated-images")
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form(generation(&prompt, "SPOD", article.id))
        .await
        .assert_ok();

    http.assert_sent(|request| {
        request.data()["prompt"] == "A royal dog\n\nwearing a crown\n\nin a castle"
            && request.data()["aspect_ratio"] == "1:1"
    });

    Ok(())
}

#[laravel::test]
async fn a_gpt_image_prompt_asks_for_explicit_pixel_sizes(app: Application) -> laravel::Result<()> {
    const GPT_IMAGE: &str = "fal.run/openai/gpt-image-2.6/sunburst/edit";
    let http = client::fake()
        .with(GPT_IMAGE, generated(RESULT_URL))
        .with(RESULT_URL, result_image())
        .prevent_stray_requests();
    let prompt = create!(Prompt::factory() { llm: ImageModel::GptImage }).await?;
    let mug = Mug::factory().create().await?;
    let article = SpodArticle::factory().create().await?;

    for (article_type, article_id) in [("MUG", mug.id), ("SPOD", article.id)] {
        app.post("/generated-images")
            .attach("image", Attachment::fake_image("dog.png", 10, 10))
            .form(generation(&prompt, article_type, article_id))
            .await
            .assert_ok();
    }

    for (width, height) in [(1376, 768), (1024, 1024)] {
        http.assert_sent(|request| {
            let body = request.data();
            request.url().contains(GPT_IMAGE)
                && body["image_size"] == json!({ "width": width, "height": height })
                && body["quality"] == "high"
                && body["num_images"] == 1
                && body.get("aspect_ratio").is_none()
        });
    }

    Ok(())
}

#[laravel::test]
async fn a_customer_without_coins_is_refused_before_anything_is_paid(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let customer = User::factory().create().await?;
    create!(MagicCoinBalance {
        user_id: customer.id,
        balance: 0
    })
    .await?;
    let mug = Mug::factory().create().await?;
    let prompt = Prompt::factory().create().await?;

    app.post("/generated-images")
        .acting_as(&customer)
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form(generation(&prompt, "MUG", mug.id))
        .await
        .assert_status(402);

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_signed_in_customer_pays_with_their_own_coins(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(GENERATION, generated(RESULT_URL))
        .with(RESULT_URL, result_image());
    let customer = User::factory().create().await?;
    let mug = create!(Mug::factory() { print_aspect_ratio: PrintAspectRatio::Square }).await?;
    let prompt = Prompt::factory().create().await?;

    app.post("/generated-images")
        .acting_as(&customer)
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form(generation(&prompt, "MUG", mug.id))
        .await
        .assert_ok()
        .assert_cookie_missing("voenix_guest");

    app.assert_database_has(
        "magic_coin_balances",
        json!({ "user_id": customer.id, "balance": MagicCoinBalance::INITIAL - 1 }),
    )
    .await;
    assert_eq!(guest_balance().await?, None);

    Ok(())
}

#[laravel::test]
async fn an_unknown_article_or_unusable_prompt_costs_nothing(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let mug = Mug::factory().create().await?;
    let prompt = Prompt::factory().create().await?;
    let archived = create!(Prompt::factory() { archived: true }).await?;
    let inactive = create!(Prompt::factory() { active: false }).await?;

    for (prompt, article_type, article_id) in [
        (&prompt, "MUG", mug.id + 1),
        (&prompt, "SPOD", mug.id),
        (&archived, "MUG", mug.id),
        (&inactive, "MUG", mug.id),
    ] {
        app.post("/generated-images")
            .attach("image", Attachment::fake_image("dog.png", 10, 10))
            .form(generation(prompt, article_type, article_id))
            .await
            .assert_not_found();
    }

    http.assert_nothing_sent();
    app.assert_database_count("magic_coin_balances", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_coin_comes_back_when_the_provider_delivers_nothing(app: Application) -> laravel::Result<()> {
    let mug = Mug::factory().create().await?;
    let prompt = Prompt::factory().create().await?;

    for (answer, download) in [
        (client::response().status(500), None),
        (client::response().json(json!({ "images": [] })), None),
        (
            client::response().json(generated("https://169.254.169.254/latest/meta-data")),
            None,
        ),
        (
            client::response().json(generated(RESULT_URL)),
            Some(client::response().body("not an image")),
        ),
    ] {
        let mut http = client::fake().with(GENERATION, answer);
        if let Some(download) = download {
            http = http.with(RESULT_URL, download);
        }

        app.post("/generated-images")
            .attach("image", Attachment::fake_image("dog.png", 10, 10))
            .form(generation(&prompt, "MUG", mug.id))
            .await
            .assert_status(502);

        http.assert_not_sent(|request| request.url().contains("169.254"));
    }

    let balances = MagicCoinBalance::query().pluck(MagicCoinBalance::balance).await?;
    assert!(
        balances.iter().all(|balance| *balance == MagicCoinBalance::INITIAL),
        "{balances:?}"
    );

    Ok(())
}

#[laravel::test]
async fn a_guest_keeps_the_cookie_of_a_failed_first_generation(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(GENERATION, client::response().status(500));
    let mug = Mug::factory().create().await?;
    let prompt = Prompt::factory().create().await?;

    app.post("/generated-images")
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form(generation(&prompt, "MUG", mug.id))
        .header("accept", "application/json")
        .await
        .assert_status(502)
        .assert_cookie_present("voenix_guest")
        .assert_json(json!({ "message": "The image could not be generated." }));

    Ok(())
}

#[laravel::test]
async fn a_result_is_followed_through_safe_redirects_only(app: Application) -> laravel::Result<()> {
    let mug = Mug::factory().create().await?;
    let prompt = Prompt::factory().create().await?;
    let redirect_to = |location: &str| client::response().status(302).header("location", location);

    let http = client::fake()
        .with(GENERATION, generated(RESULT_URL))
        .with(RESULT_URL, redirect_to("https://cdn.fal.media/final.png"))
        .with("cdn.fal.media/final.png", result_image());
    app.post("/generated-images")
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form(generation(&prompt, "MUG", mug.id))
        .await
        .assert_ok();
    http.assert_sent_count(3);
    drop(http);

    let http = client::fake()
        .with(GENERATION, generated(RESULT_URL))
        .with(RESULT_URL, redirect_to("http://127.0.0.1/final.png"));
    app.post("/generated-images")
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form(generation(&prompt, "MUG", mug.id))
        .await
        .assert_status(502);
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn the_upload_must_be_an_image(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let mug = Mug::factory().create().await?;
    let prompt = Prompt::factory().create().await?;

    app.post("/generated-images")
        .header("accept", "application/json")
        .attach("image", Attachment::fake("notes.txt", 1))
        .form(generation(&prompt, "MUG", mug.id))
        .await
        .assert_invalid(&["image"]);
    app.post("/generated-images")
        .header("accept", "application/json")
        .attach("image", Attachment::fake_image("dog.png", 10, 10))
        .form([("prompt_id", "x"), ("article_type", "CUP"), ("article_id", "1")])
        .await
        .assert_invalid(&["prompt_id", "article_type"]);
    app.post("/generated-images")
        .header("accept", "application/json")
        .form(generation(&prompt, "MUG", mug.id))
        .await
        .assert_invalid(&["image"]);

    http.assert_nothing_sent();

    Ok(())
}
