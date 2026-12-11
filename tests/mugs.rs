use app::models::{ArticleCategory, ArticleSubcategory, Mug, MugVariant, Price, Supplier, User, Vat};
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

fn variant(name: &str, is_default: bool) -> serde_json::Value {
    json!({
        "id": null,
        "name": name,
        "inside_color_code": "#ffffff",
        "outside_color_code": "#000000",
        "is_default": is_default,
        "active": true,
        "example_image_filename": null,
    })
}

/// A complete, active mug.
fn mug(category: &ArticleCategory, vat: &Vat) -> serde_json::Value {
    json!({
        "name": "Classic",
        "description_short": "A classic mug",
        "description_long": "A classic white mug for every day",
        "active": true,
        "article_category_id": category.id,
        "article_subcategory_id": null,
        "supplier_id": null,
        "supplier_article_name": null,
        "supplier_article_number": null,
        "height_mm": 95,
        "diameter_mm": 82,
        "print_template_width_mm": 200,
        "print_template_height_mm": 90,
        "filling_quantity": "325 ml",
        "dishwasher_safe": true,
        "document_format_width_mm": 210,
        "document_format_height_mm": 100,
        "document_format_margin_bottom_mm": 0,
        "mug_variants": [variant("White", true)],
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
        .put(&MugVariant::example_image_path(name), "image")
        .await
}

async fn example_image_exists(name: &str) -> laravel::Result<bool> {
    storage::disk("public")?
        .exists(&MugVariant::example_image_path(name))
        .await
}

#[laravel::test]
async fn only_administrators_manage_mugs(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let vat = Vat::factory().create().await?;
    let category = ArticleCategory::factory().create().await?;
    let existing = Mug::factory().create().await?;

    app.get("/admin/mugs")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/admin/mugs")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.get("/admin/mugs/create")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.get(format!("/admin/mugs/{}/edit", existing.id))
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/mugs")
        .acting_as(&customer)
        .json(mug(&category, &vat))
        .await
        .assert_forbidden();
    app.put(format!("/admin/mugs/{}", existing.id))
        .acting_as(&customer)
        .json(mug(&category, &vat))
        .await
        .assert_forbidden();
    app.put(format!("/admin/mugs/{}/position", existing.id))
        .acting_as(&customer)
        .json(json!({ "position": 1 }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/mugs/{}", existing.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/admin/mug-variant-example-images")
        .acting_as(&customer)
        .attach("file", Attachment::fake_image("example.png", 10, 10))
        .await
        .assert_forbidden();

    app.assert_database_count("mugs", 1).await;
    app.assert_database_count("prices", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_mugs_in_order_with_what_they_reference(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let category = create!(ArticleCategory::factory() { name: "Mugs" }).await?;
    let subcategory = create!(ArticleSubcategory::factory() { article_category: &category, name: "Espresso" }).await?;
    let supplier = create!(Supplier::factory() { name: "Acme" }).await?;
    let price = create!(Price::factory() { sales_total_input_cents: 2500 }).await?;
    create!(Mug::factory() { name: "Second", position: 2 }).await?;
    let first = create!(Mug::factory() {
        name: "First",
        position: 1,
        article_category_id: category.id,
        article_subcategory_id: subcategory.id,
        supplier_id: supplier.id,
        price_id: price.id,
    })
    .await?;
    create!(MugVariant::factory() { mug: &first, name: "Black", example_image_filename: "black.png" }).await?;
    create!(MugVariant::factory() { mug: &first, name: "White", is_default: true }).await?;

    app.get("/admin/mugs")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Mugs/Index")
        .has_count("mugs", 2)
        .equals("mugs.0.name", "First")
        .equals("mugs.0.article_category.name", "Mugs")
        .equals("mugs.0.article_subcategory.name", "Espresso")
        .equals("mugs.0.supplier.name", "Acme")
        .equals("mugs.0.price.sales_total.gross", 2500)
        .has_count("mugs.0.mug_variants", 2)
        .equals("mugs.0.mug_variants.0.name", "White")
        .equals("mugs.1.name", "Second")
        .equals("mugs.1.price", serde_json::Value::Null)
        .has_count("categories", 1)
        .has_count("subcategories", 1);

    Ok(())
}

#[laravel::test]
async fn the_editor_shows_the_mug_its_price_and_the_choices(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Vat::factory() { is_default: true }).await?;
    Supplier::factory().create().await?;
    let price = create!(Price::factory() { sales_total_input_cents: 1500 }).await?;
    let stored = create!(Mug::factory() { price_id: price.id }).await?;
    create!(MugVariant::factory() { mug: &stored, name: "Black" }).await?;
    create!(MugVariant::factory() { mug: &stored, name: "White", is_default: true }).await?;

    app.get("/admin/mugs/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Mugs/Edit")
        .equals("mug", serde_json::Value::Null)
        .equals("price", serde_json::Value::Null)
        .equals("default_price.sales_total.gross", 0)
        .has_count("suppliers", 1)
        .has_count("vats", 3);
    app.get(format!("/admin/mugs/{}/edit", stored.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("mug.id", stored.id)
        .equals("mug.mug_variants.0.name", "White")
        .equals("mug.mug_variants.1.name", "Black")
        .equals("price.sales_total.gross", 1500);

    Ok(())
}

#[laravel::test]
async fn a_new_mug_goes_last_with_its_details_variants_and_price(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let vat = create!(Vat::factory() { percent: 19 }).await?;
    let category = ArticleCategory::factory().create().await?;
    let subcategory = create!(ArticleSubcategory::factory() { article_category: &category }).await?;
    let supplier = Supplier::factory().create().await?;
    create!(Mug::factory() { position: 1 }).await?;
    store_example_image("white.png").await?;

    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(with(
            mug(&category, &vat),
            json!({
                "article_subcategory_id": subcategory.id,
                "supplier_id": supplier.id,
                "supplier_article_number": "M-1",
                "mug_variants": [
                    with(variant("White", true), json!({ "example_image_filename": "white.png" })),
                    variant("Black", false),
                ],
            }),
        ))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/Mugs/Index")
        .flash("toast", "Classic was created.");

    let created = Mug::query().filter(Mug::name.eq("Classic")).first().await?.unwrap();
    assert_eq!(created.position, 2);
    assert!(created.active);
    assert_eq!(created.article_subcategory_id, Some(subcategory.id));
    assert_eq!(created.supplier_id, Some(supplier.id));
    assert_eq!(created.height_mm, Some(95));
    assert_eq!(created.document_format_margin_bottom_mm, Some(0));
    assert_eq!(created.dishwasher_safe, Some(true));
    let price = Price::find_or_fail(created.price_id.unwrap()).await?;
    assert_eq!(price.sales_total_input_cents, 1990);
    app.assert_database_has(
        "mug_variants",
        json!({ "mug_id": created.id, "name": "White", "is_default": true, "example_image_filename": "white.png" }),
    )
    .await;
    app.assert_database_has(
        "mug_variants",
        json!({ "mug_id": created.id, "name": "Black", "is_default": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn omitted_flags_take_the_defaults_of_the_source(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = create!(Vat::factory() { percent: 19 }).await?;
    let category = ArticleCategory::factory().create().await?;
    let mut input = mug(&category, &vat);
    let fields = input.as_object_mut().unwrap();
    fields.remove("active");
    fields.remove("dishwasher_safe");
    let mut white = variant("White", true);
    white.as_object_mut().unwrap().remove("active");
    let mut black = variant("Black", false);
    black.as_object_mut().unwrap().remove("is_default");
    black.as_object_mut().unwrap().remove("active");
    fields.insert("mug_variants".to_owned(), json!([white, black]));

    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(input)
        .await
        .assert_redirect();

    let created = Mug::query().filter(Mug::name.eq("Classic")).first().await?.unwrap();
    assert!(!created.active);
    assert_eq!(created.dishwasher_safe, Some(false));
    app.assert_database_has(
        "mug_variants",
        json!({ "mug_id": created.id, "name": "White", "is_default": true, "active": false }),
    )
    .await;
    app.assert_database_has(
        "mug_variants",
        json!({ "mug_id": created.id, "name": "Black", "is_default": false, "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_inactive_mug_may_be_incomplete(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(json!({
            "name": "Draft",
            "description_short": "Short",
            "description_long": "Long",
            "active": false,
            "price": null,
        }))
        .await
        .assert_redirect();

    let created = Mug::query().first().await?.unwrap();
    assert_eq!(created.price_id, None);
    assert_eq!(created.height_mm, None);
    assert_eq!(created.dishwasher_safe, None);
    app.assert_database_count("mug_variants", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_active_mug_must_be_complete(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = Vat::factory().create().await?;
    let category = ArticleCategory::factory().create().await?;

    let incomplete = json!({
        "name": "Classic",
        "description_short": "Short",
        "description_long": "Long",
        "active": true,
        "mug_variants": [with(variant("White", true), json!({ "active": false }))],
    });

    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(incomplete.clone())
        .await
        .assert_invalid(&["article_category_id"]);
    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(with(incomplete, json!({ "article_category_id": category.id })))
        .await
        .assert_invalid(&[
            "height_mm",
            "dishwasher_safe",
            "document_format_margin_bottom_mm",
            "mug_variants",
            "price",
        ]);
    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(with(
            mug(&category, &vat),
            json!({ "active": false, "price": null, "diameter_mm": null }),
        ))
        .await
        .assert_invalid(&["diameter_mm"]);

    app.assert_database_count("mugs", 0).await;
    app.assert_database_count("prices", 0).await;

    Ok(())
}

#[laravel::test]
async fn mug_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let vat = Vat::factory().create().await?;
    let category = ArticleCategory::factory().create().await?;
    let elsewhere = ArticleSubcategory::factory().create().await?;

    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(with(
            mug(&category, &vat),
            json!({
                "name": " ",
                "height_mm": 0,
                "document_format_margin_bottom_mm": -1,
                "supplier_id": 999,
                "mug_variants": [variant("", true), variant("Black", true)],
            }),
        ))
        .await
        .assert_invalid(&[
            "name",
            "height_mm",
            "document_format_margin_bottom_mm",
            "supplier_id",
            "mug_variants.0.name",
        ]);
    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(with(
            mug(&category, &vat),
            json!({ "mug_variants": [variant("White", true), variant("Black", true)] }),
        ))
        .await
        .assert_invalid(&["mug_variants"]);
    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(with(
            mug(&category, &vat),
            json!({ "article_subcategory_id": elsewhere.id }),
        ))
        .await
        .assert_invalid(&["article_subcategory_id"]);
    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(with(
            mug(&category, &vat),
            json!({ "mug_variants": [with(variant("White", true), json!({ "example_image_filename": "../secret.png" }))] }),
        ))
        .await
        .assert_invalid(&["mug_variants.0.example_image_filename"]);
    app.post("/admin/mugs")
        .acting_as(&admin)
        .json(with(mug(&category, &vat), json!({ "price": price(&vat, -1) })))
        .await
        .assert_invalid(&["price.sales_total_input_cents"]);

    app.assert_database_count("mugs", 0).await;
    app.assert_database_count("prices", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_update_rewrites_the_variants_and_keeps_position_and_price_row(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let vat = Vat::factory().create().await?;
    let category = ArticleCategory::factory().create().await?;
    let price = Price::factory().create().await?;
    for name in ["kept-old.png", "kept-new.png", "removed.png"] {
        store_example_image(name).await?;
    }
    let stored = create!(Mug::factory() { position: 3, price_id: price.id }).await?;
    let kept = create!(MugVariant::factory() {
        mug: &stored,
        name: "White",
        is_default: true,
        example_image_filename: "kept-old.png",
    })
    .await?;
    let removed = create!(MugVariant::factory() {
        mug: &stored,
        name: "Red",
        example_image_filename: "removed.png",
    })
    .await?;

    app.put(format!("/admin/mugs/{}", stored.id))
        .acting_as(&admin)
        .json(with(
            mug(&category, &vat),
            json!({
                "name": "Renamed",
                "mug_variants": [
                    with(
                        variant("Snow", false),
                        json!({ "id": kept.id, "example_image_filename": "kept-new.png" }),
                    ),
                    variant("Black", true),
                ],
            }),
        ))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Renamed was saved.");

    let updated = Mug::find_or_fail(stored.id).await?;
    assert_eq!(updated.position, 3);
    assert_eq!(updated.price_id, Some(price.id));
    app.assert_database_has("prices", json!({ "id": price.id, "sales_total_input_cents": 1990 }))
        .await;
    app.assert_database_has(
        "mug_variants",
        json!({ "id": kept.id, "name": "Snow", "is_default": false, "example_image_filename": "kept-new.png" }),
    )
    .await;
    app.assert_database_has(
        "mug_variants",
        json!({ "mug_id": stored.id, "name": "Black", "is_default": true }),
    )
    .await;
    app.assert_database_missing("mug_variants", json!({ "id": removed.id }))
        .await;
    assert!(!example_image_exists("kept-old.png").await?);
    assert!(!example_image_exists("removed.png").await?);
    assert!(example_image_exists("kept-new.png").await?);

    Ok(())
}

#[laravel::test]
async fn an_update_without_a_price_keeps_the_stored_one(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = Vat::factory().create().await?;
    let category = ArticleCategory::factory().create().await?;
    let price = create!(Price::factory() { sales_total_input_cents: 1234 }).await?;
    let stored = create!(Mug::factory() { price_id: price.id }).await?;
    let other = Mug::factory().create().await?;
    let foreign = create!(MugVariant::factory() { mug: &other }).await?;

    app.put(format!("/admin/mugs/{}", stored.id))
        .acting_as(&admin)
        .json(with(mug(&category, &vat), json!({ "price": null })))
        .await
        .assert_redirect();

    app.assert_database_has("mugs", json!({ "id": stored.id, "price_id": price.id, "active": true }))
        .await;
    app.assert_database_has("prices", json!({ "id": price.id, "sales_total_input_cents": 1234 }))
        .await;

    app.put(format!("/admin/mugs/{}", stored.id))
        .acting_as(&admin)
        .json(with(
            mug(&category, &vat),
            json!({ "mug_variants": [with(variant("White", true), json!({ "id": foreign.id }))] }),
        ))
        .await
        .assert_invalid(&["mug_variants"]);
    app.assert_database_has("mug_variants", json!({ "id": foreign.id, "mug_id": other.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_deleted_mug_takes_its_variants_price_and_images_along(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    store_example_image("white.png").await?;
    let price = Price::factory().create().await?;
    let first = create!(Mug::factory() { position: 1, price_id: price.id, name: "Classic" }).await?;
    let second = create!(Mug::factory() { position: 2 }).await?;
    create!(MugVariant::factory() { mug: &first, is_default: true, example_image_filename: "white.png" }).await?;

    app.delete(format!("/admin/mugs/{}", first.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Classic was deleted.");

    app.assert_database_missing("mugs", json!({ "id": first.id })).await;
    app.assert_database_count("mug_variants", 0).await;
    app.assert_database_count("prices", 0).await;
    app.assert_database_has("mugs", json!({ "id": second.id, "position": 1 }))
        .await;
    assert!(!example_image_exists("white.png").await?);

    Ok(())
}

#[laravel::test]
async fn deleting_returns_to_the_list_with_its_filters(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let filtered = Mug::factory().create().await?;
    let unfiltered = create!(Mug::factory() { position: 2 }).await?;

    app.delete(format!("/admin/mugs/{}?category=3&search=cup", filtered.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/mugs?category=3&search=cup");
    app.delete(format!("/admin/mugs/{}", unfiltered.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/mugs");

    Ok(())
}

#[laravel::test]
async fn a_mug_moves_to_the_place_of_another(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let first = create!(Mug::factory() { position: 1 }).await?;
    let second = create!(Mug::factory() { position: 2 }).await?;
    let third = create!(Mug::factory() { position: 3 }).await?;

    app.put(format!("/admin/mugs/{}/position", third.id))
        .acting_as(&admin)
        .json(json!({ "position": 1 }))
        .await
        .assert_redirect();

    for (mug, position) in [(&third, 1), (&first, 2), (&second, 3)] {
        app.assert_database_has("mugs", json!({ "id": mug.id, "position": position }))
            .await;
    }

    Ok(())
}

#[laravel::test]
async fn an_example_image_is_uploaded_before_the_mug_is_saved(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let disk = storage::fake("public")?;

    app.post("/admin/mug-variant-example-images")
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("file", Attachment::fake_image("example.png", 10, 10))
        .await
        .assert_ok();

    let files: Vec<String> = storage::disk("public")?
        .files(MugVariant::EXAMPLE_IMAGE_FOLDER)
        .try_collect()
        .await?;
    assert_eq!(files.len(), 1);
    disk.assert_exists(&files[0]).await;

    Ok(())
}

#[laravel::test]
async fn what_mugs_reference_is_kept(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let category = ArticleCategory::factory().create().await?;
    let other = create!(ArticleCategory::factory() { position: 2 }).await?;
    let subcategory = create!(ArticleSubcategory::factory() { article_category: &category }).await?;
    let supplier = Supplier::factory().create().await?;
    create!(Mug::factory() {
        article_category_id: category.id,
        article_subcategory_id: subcategory.id,
        supplier_id: supplier.id,
    })
    .await?;

    app.delete(format!("/admin/article-subcategories/{}", subcategory.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["article_subcategory"]);
    app.put(format!("/admin/article-subcategories/{}", subcategory.id))
        .acting_as(&admin)
        .json(json!({ "article_category_id": other.id, "name": subcategory.name, "active": true }))
        .await
        .assert_invalid(&["article_category_id"]);
    app.delete(format!("/admin/article-categories/{}", category.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["article_category"]);
    app.delete(format!("/admin/suppliers/{}", supplier.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["supplier"]);

    app.assert_database_has(
        "article_subcategories",
        json!({ "id": subcategory.id, "article_category_id": category.id }),
    )
    .await;
    app.assert_database_has("suppliers", json!({ "id": supplier.id })).await;

    Ok(())
}
