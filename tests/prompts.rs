use app::models::{
    ImageModel, Price, Prompt, PromptCategory, PromptSlot, PromptSlotVariant, PromptSubcategory, SalesActiveRow, User,
    Vat,
};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

fn price(vat: &Vat, sales_total_cents: i32) -> serde_json::Value {
    json!({
        "purchase_vat_id": vat.id,
        "purchase_calculation_mode": "NET",
        "purchase_active_row": "COST",
        "purchase_price_input_cents": 0,
        "purchase_cost_input_cents": 0,
        "purchase_cost_percent": 0,
        "sales_vat_id": vat.id,
        "sales_calculation_mode": "GROSS",
        "sales_active_row": "TOTAL",
        "sales_margin_input_cents": 0,
        "sales_margin_percent": 0,
        "sales_total_input_cents": sales_total_cents,
        "discount_type": null,
        "discount_value": null,
    })
}

fn prompt(category: &PromptCategory, vat: &Vat) -> serde_json::Value {
    json!({
        "title": "Watercolor",
        "prompt_text": "Paint it in watercolor",
        "prompt_category_id": category.id,
        "prompt_subcategory_id": null,
        "example_image_filename": null,
        "llm": "openai/gpt-image-2.6/sunburst/edit",
        "active": true,
        "archived": false,
        "prompt_slot_variant_ids": [],
        "price": price(vat, 1990),
    })
}

fn with(mut value: serde_json::Value, changes: serde_json::Value) -> serde_json::Value {
    for (field, change) in changes.as_object().unwrap() {
        value[field] = change.clone();
    }
    value
}

async fn store_example_image(name: &str) -> laravel::Result<()> {
    storage::disk("public")?
        .put(&Prompt::example_image_path(name), "image")
        .await
}

#[laravel::test]
async fn only_administrators_manage_prompts(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let vat = Vat::factory().create().await?;
    let existing = Prompt::factory().create().await?;
    let category = PromptCategory::find_or_fail(existing.prompt_category_id).await?;

    app.get("/admin/prompts")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/admin/prompts")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.get("/admin/prompts/create")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.get(format!("/admin/prompts/{}/edit", existing.id))
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/prompts")
        .acting_as(&customer)
        .json(prompt(&category, &vat))
        .await
        .assert_forbidden();
    app.put(format!("/admin/prompts/{}", existing.id))
        .acting_as(&customer)
        .json(prompt(&category, &vat))
        .await
        .assert_forbidden();
    app.put(format!("/admin/prompts/{}/position", existing.id))
        .acting_as(&customer)
        .json(json!({ "position": 1 }))
        .await
        .assert_forbidden();
    app.post("/admin/prompt-example-images")
        .acting_as(&customer)
        .attach("file", Attachment::fake_image("example.png", 10, 10))
        .await
        .assert_forbidden();

    app.assert_database_count("prompts", 1).await;
    app.assert_database_count("prices", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_prompts_in_order_with_their_price(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let category = create!(PromptCategory::factory() { name: "Animals" }).await?;
    let subcategory = create!(PromptSubcategory::factory() { prompt_category: &category, name: "Cats" }).await?;
    let price = create!(Price::factory() {
        sales_active_row: SalesActiveRow::Total,
        sales_total_input_cents: 2500,
    })
    .await?;
    create!(Prompt::factory() { prompt_category: &category, title: "Second", position: 2 }).await?;
    create!(Prompt::factory() {
        prompt_category: &category,
        prompt_subcategory_id: subcategory.id,
        price_id: price.id,
        title: "First",
        position: 1,
    })
    .await?;

    app.get("/admin/prompts")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Prompts/Index")
        .has_count("prompts", 2)
        .equals("prompts.0.title", "First")
        .equals("prompts.0.prompt_category.name", "Animals")
        .equals("prompts.0.prompt_subcategory.name", "Cats")
        .equals("prompts.0.price.sales_total.gross", 2500)
        .equals("prompts.1.title", "Second")
        .equals("prompts.1.price", serde_json::Value::Null)
        .has_count("categories", 1)
        .has_count("subcategories", 1);

    Ok(())
}

#[laravel::test]
async fn the_editor_shows_the_prompt_its_price_and_the_choices(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Vat::factory() { is_default: true }).await?;
    let price = create!(Price::factory() { sales_total_input_cents: 1500 }).await?;
    let stored = create!(Prompt::factory() { price_id: price.id }).await?;
    let variant = PromptSlotVariant::factory().create().await?;
    stored.prompt_slot_variants().attach(&variant).await?;

    app.get("/admin/prompts/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Prompts/Edit")
        .equals("prompt", serde_json::Value::Null)
        .equals("price", serde_json::Value::Null)
        .equals("default_price.sales_total.gross", 0)
        .has_count("categories", 1)
        .has_count("slots", 1)
        .has_count("variants", 1)
        .has_count("vats", 3);
    app.get(format!("/admin/prompts/{}/edit", stored.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("prompt.id", stored.id)
        .equals("prompt.prompt_slot_variants.0.id", variant.id)
        .equals("price.sales_total.gross", 1500);

    Ok(())
}

#[laravel::test]
async fn a_new_prompt_goes_last_with_its_price_and_slot_variants(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let vat = create!(Vat::factory() { percent: 19 }).await?;
    let category = PromptCategory::factory().create().await?;
    let subcategory = create!(PromptSubcategory::factory() { prompt_category: &category }).await?;
    let subject = PromptSlotVariant::factory().create().await?;
    let background = PromptSlotVariant::factory().create().await?;
    create!(Prompt::factory() { position: 1 }).await?;
    store_example_image("example.png").await?;

    app.post("/admin/prompts")
        .acting_as(&admin)
        .json(with(
            prompt(&category, &vat),
            json!({
                "prompt_subcategory_id": subcategory.id,
                "example_image_filename": "example.png",
                "prompt_slot_variant_ids": [background.id, subject.id, background.id],
            }),
        ))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Prompts/Index")
        .flash("toast", "Watercolor was created.");

    let created = Prompt::query()
        .filter(Prompt::title.eq("Watercolor"))
        .first()
        .await?
        .unwrap();
    assert_eq!(created.position, 2);
    assert_eq!(created.prompt_subcategory_id, Some(subcategory.id));
    assert_eq!(created.example_image_filename.as_deref(), Some("example.png"));
    assert_eq!(created.llm, ImageModel::GptImage);
    let price = Price::find_or_fail(created.price_id.unwrap()).await?;
    assert_eq!(price.sales_total_input_cents, 1990);
    let mut variant_ids = created
        .prompt_slot_variants()
        .query()
        .pluck(PromptSlotVariant::id)
        .await?;
    variant_ids.sort_unstable();
    assert_eq!(variant_ids, vec![subject.id, background.id]);

    Ok(())
}

#[laravel::test]
async fn saving_returns_to_the_list_with_its_filters(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = Vat::factory().create().await?;
    let category = PromptCategory::factory().create().await?;

    app.post("/admin/prompts?category=2&status=archived")
        .acting_as(&admin)
        .json(prompt(&category, &vat))
        .await
        .assert_redirect_to("/admin/prompts?category=2&status=archived");

    Ok(())
}

#[laravel::test]
async fn prompt_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let vat = Vat::factory().create().await?;
    let category = PromptCategory::factory().create().await?;
    let elsewhere = PromptSubcategory::factory().create().await?;

    app.post("/admin/prompts")
        .acting_as(&admin)
        .json(with(
            prompt(&category, &vat),
            json!({ "title": " ", "prompt_text": "", "prompt_slot_variant_ids": [999] }),
        ))
        .await
        .assert_invalid(&["title", "prompt_text", "prompt_slot_variant_ids.0"]);
    app.post("/admin/prompts")
        .acting_as(&admin)
        .json(with(prompt(&category, &vat), json!({ "prompt_category_id": 999 })))
        .await
        .assert_invalid(&["prompt_category_id"]);
    app.post("/admin/prompts")
        .acting_as(&admin)
        .json(with(
            prompt(&category, &vat),
            json!({ "prompt_subcategory_id": elsewhere.id }),
        ))
        .await
        .assert_invalid(&["prompt_subcategory_id"]);
    app.post("/admin/prompts")
        .acting_as(&admin)
        .json(with(
            prompt(&category, &vat),
            json!({ "example_image_filename": "missing.png" }),
        ))
        .await
        .assert_invalid(&["example_image_filename"]);
    app.post("/admin/prompts")
        .acting_as(&admin)
        .json(with(
            prompt(&category, &vat),
            json!({ "example_image_filename": "../secret.png" }),
        ))
        .await
        .assert_invalid(&["example_image_filename"]);
    app.post("/admin/prompts")
        .acting_as(&admin)
        .json(with(prompt(&category, &vat), json!({ "price": price(&vat, -1) })))
        .await
        .assert_invalid(&["price.sales_total_input_cents"]);
    app.post("/admin/prompts")
        .acting_as(&admin)
        .json(with(prompt(&category, &vat), json!({ "llm": "gpt-image-1" })))
        .await
        .assert_invalid(&["llm"]);

    app.assert_database_count("prompts", 0).await;
    app.assert_database_count("prices", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_update_keeps_position_and_price_row_and_drops_the_replaced_image(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let vat = Vat::factory().create().await?;
    let category = PromptCategory::factory().create().await?;
    let price = Price::factory().create().await?;
    let kept = PromptSlotVariant::factory().create().await?;
    let dropped = PromptSlotVariant::factory().create().await?;
    store_example_image("old.png").await?;
    store_example_image("new.png").await?;
    let stored = create!(Prompt::factory() {
        position: 3,
        price_id: price.id,
        example_image_filename: "old.png",
        llm: ImageModel::GptImage,
    })
    .await?;
    stored.prompt_slot_variants().attach([&kept, &dropped]).await?;
    let mut without_model = prompt(&category, &vat);
    without_model.as_object_mut().unwrap().remove("llm");

    app.put(format!("/admin/prompts/{}", stored.id))
        .acting_as(&admin)
        .json(with(
            without_model,
            json!({
                "title": "Oil",
                "active": false,
                "archived": true,
                "example_image_filename": "new.png",
                "prompt_slot_variant_ids": [kept.id],
            }),
        ))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Oil was saved.");

    let updated = Prompt::find_or_fail(stored.id).await?;
    assert_eq!(updated.position, 3);
    assert_eq!(updated.price_id, Some(price.id));
    assert_eq!(updated.prompt_category_id, category.id);
    assert_eq!(updated.llm, ImageModel::NanoBanana);
    assert!(!updated.active && updated.archived);
    assert_eq!(
        updated
            .prompt_slot_variants()
            .query()
            .pluck(PromptSlotVariant::id)
            .await?,
        vec![kept.id]
    );
    app.assert_database_has("prices", json!({ "id": price.id, "sales_total_input_cents": 1990 }))
        .await;
    let disk = storage::disk("public")?;
    assert!(!disk.exists(&Prompt::example_image_path("old.png")).await?);
    assert!(disk.exists(&Prompt::example_image_path("new.png")).await?);

    Ok(())
}

#[laravel::test]
async fn an_image_another_prompt_shows_is_kept(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let vat = Vat::factory().create().await?;
    let category = PromptCategory::factory().create().await?;
    store_example_image("shared.png").await?;
    let stored = create!(Prompt::factory() { example_image_filename: "shared.png" }).await?;
    create!(Prompt::factory() { example_image_filename: "shared.png", position: 2 }).await?;

    app.put(format!("/admin/prompts/{}", stored.id))
        .acting_as(&admin)
        .json(prompt(&category, &vat))
        .await
        .assert_redirect();

    assert!(
        storage::disk("public")?
            .exists(&Prompt::example_image_path("shared.png"))
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn a_prompt_without_a_price_gets_one(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = Vat::factory().create().await?;
    let category = PromptCategory::factory().create().await?;
    let stored = Prompt::factory().create().await?;

    app.put(format!("/admin/prompts/{}", stored.id))
        .acting_as(&admin)
        .json(prompt(&category, &vat))
        .await
        .assert_redirect();

    let price_id = Prompt::find_or_fail(stored.id).await?.price_id.unwrap();
    app.assert_database_has("prices", json!({ "id": price_id, "sales_total_input_cents": 1990 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_prompt_moves_to_the_place_of_another(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let first = create!(Prompt::factory() { position: 1 }).await?;
    let second = create!(Prompt::factory() { position: 2 }).await?;
    let third = create!(Prompt::factory() { position: 3 }).await?;

    app.put(format!("/admin/prompts/{}/position", third.id))
        .acting_as(&admin)
        .json(json!({ "position": 1 }))
        .await
        .assert_redirect();

    for (prompt, position) in [(&third, 1), (&first, 2), (&second, 3)] {
        app.assert_database_has("prompts", json!({ "id": prompt.id, "position": position }))
            .await;
    }
    app.put(format!("/admin/prompts/{}/position", third.id))
        .acting_as(&admin)
        .json(json!({ "position": 0 }))
        .await
        .assert_invalid(&["position"]);

    Ok(())
}

#[laravel::test]
async fn an_example_image_is_uploaded_before_the_prompt_is_saved(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let disk = storage::fake("public")?;

    app.post("/admin/prompt-example-images")
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("file", Attachment::fake_image("example.png", 10, 10))
        .await
        .assert_ok();

    let files: Vec<String> = storage::disk("public")?
        .files(Prompt::EXAMPLE_IMAGE_FOLDER)
        .try_collect()
        .await?;
    assert_eq!(files.len(), 1);
    disk.assert_exists(&files[0]).await;

    app.post("/admin/prompt-example-images")
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(b"not an image".to_vec(), "example.png"))
        .await
        .assert_invalid(&["file"]);

    Ok(())
}

#[laravel::test]
async fn slot_variants_and_subcategories_that_prompts_use_are_kept(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let category = PromptCategory::factory().create().await?;
    let other = create!(PromptCategory::factory() { position: 2 }).await?;
    let subcategory = create!(PromptSubcategory::factory() { prompt_category: &category }).await?;
    let slot = PromptSlot::factory().create().await?;
    let variant = create!(PromptSlotVariant::factory() { prompt_slot: &slot }).await?;
    let stored = create!(Prompt::factory() {
        prompt_category: &category,
        prompt_subcategory_id: subcategory.id,
    })
    .await?;
    stored.prompt_slot_variants().attach(&variant).await?;

    app.get("/admin/prompt-slots")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("variants.0.prompts_count", 1);
    app.delete(format!("/admin/prompt-slot-variants/{}", variant.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["prompt_slot_variant"]);
    app.delete(format!("/admin/prompt-subcategories/{}", subcategory.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["prompt_subcategory"]);
    app.put(format!("/admin/prompt-subcategories/{}", subcategory.id))
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": other.id, "name": subcategory.name, "active": true }))
        .await
        .assert_invalid(&["prompt_category_id"]);
    app.delete(format!("/admin/prompt-categories/{}", category.id))
        .acting_as(&admin)
        .await
        .assert_invalid_messages(&[("prompt_category", "prompts")]);

    app.assert_database_has("prompt_slot_variants", json!({ "id": variant.id }))
        .await;
    app.assert_database_has(
        "prompt_subcategories",
        json!({ "id": subcategory.id, "prompt_category_id": category.id }),
    )
    .await;

    Ok(())
}
