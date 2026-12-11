use app::models::{ArticleCategory, ArticleSubcategory, SpodArticle, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

async fn categories(names: &[&str]) -> laravel::Result<Vec<ArticleCategory>> {
    let mut categories = Vec::new();
    for (position, name) in (1..).zip(names) {
        categories.push(create!(ArticleCategory::factory() { name: *name, position }).await?);
    }
    Ok(categories)
}

async fn subcategories(category: &ArticleCategory, names: &[&str]) -> laravel::Result<Vec<ArticleSubcategory>> {
    let mut subcategories = Vec::new();
    for (position, name) in (1..).zip(names) {
        subcategories
            .push(create!(ArticleSubcategory::factory() { article_category: category, name: *name, position }).await?);
    }
    Ok(subcategories)
}

fn example_image_path(name: &str) -> String {
    format!("{}/{name}", ArticleSubcategory::EXAMPLE_IMAGE_FOLDER)
}

async fn store_example_image(name: &str) -> laravel::Result<()> {
    storage::disk("public")?.put(&example_image_path(name), "image").await
}

async fn example_image_exists(name: &str) -> laravel::Result<bool> {
    storage::disk("public")?.exists(&example_image_path(name)).await
}

async fn assert_positions(app: &Application, table: &str, rows: &[(i64, i32)]) {
    for (id, position) in rows {
        app.assert_database_has(table, json!({ "id": id, "position": position }))
            .await;
    }
}

/// A test never commits, so the deferred position constraints are checked here instead.
async fn check_deferred_constraints() -> laravel::Result<()> {
    db::query!("SET CONSTRAINTS ALL IMMEDIATE").statement().await?;

    Ok(())
}

#[laravel::test]
async fn only_administrators_manage_article_categories(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let category = ArticleCategory::factory().create().await?;
    let subcategory = create!(ArticleSubcategory::factory() { article_category: &category }).await?;

    app.get("/admin/article-categories")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/admin/article-categories")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/article-categories")
        .acting_as(&customer)
        .json(json!({ "name": "Mugs", "active": true }))
        .await
        .assert_forbidden();
    app.put(format!("/admin/article-categories/{}/position", category.id))
        .acting_as(&customer)
        .json(json!({ "position": 1 }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/article-categories/{}", category.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/admin/article-subcategories")
        .acting_as(&customer)
        .json(json!({ "article_category_id": category.id, "name": "Espresso", "active": true }))
        .await
        .assert_forbidden();
    app.put(format!("/admin/article-subcategories/{}/position", subcategory.id))
        .acting_as(&customer)
        .json(json!({ "position": 1 }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/article-subcategories/{}", subcategory.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/admin/article-subcategory-example-images")
        .acting_as(&customer)
        .header("accept", "application/json")
        .attach("file", Attachment::fake_image("example.png", 10, 10))
        .await
        .assert_forbidden();

    app.assert_database_count("article_categories", 1).await;
    app.assert_database_count("article_subcategories", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_categories_and_subcategories_in_order(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(ArticleCategory::factory() { name: "Shirts", position: 2 }).await?;
    let mugs = create!(ArticleCategory::factory() {
        name: "Mugs",
        description: "Ceramic",
        position: 1,
        active: false,
    })
    .await?;
    create!(ArticleSubcategory::factory() { article_category: &mugs, name: "Latte", position: 2 }).await?;
    create!(ArticleSubcategory::factory() {
        article_category: &mugs,
        name: "Espresso",
        description: "Small",
        example_image_filename: "espresso.png",
        position: 1,
    })
    .await?;

    app.get("/admin/article-categories")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/ArticleCategories/Index")
        .has_count("categories", 2)
        .first("categories", |category| {
            category
                .equals("name", "Mugs")
                .equals("description", "Ceramic")
                .equals("position", 1)
                .equals("active", false)
                .etc()
        })
        .equals("categories.1.name", "Shirts")
        .has_count("subcategories", 2)
        .first("subcategories", |subcategory| {
            subcategory
                .equals("article_category_id", mugs.id)
                .equals("name", "Espresso")
                .equals("description", "Small")
                .equals("example_image_filename", "espresso.png")
                .equals("position", 1)
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn a_new_category_goes_last(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    categories(&["Mugs"]).await?;

    app.post("/admin/article-categories")
        .acting_as(&admin)
        .json(json!({ "name": " Shirts ", "description": " ", "active": false }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/ArticleCategories/Index")
        .flash("toast", "Shirts was created.");

    app.assert_database_has(
        "article_categories",
        json!({ "name": "Shirts", "description": null, "position": 2, "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_omitted_active_flag_makes_categories_active(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/article-categories")
        .acting_as(&admin)
        .json(json!({ "name": "Mugs" }))
        .await
        .assert_redirect();
    let category = ArticleCategory::query().first().await?.unwrap();
    assert!(category.active);

    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({ "article_category_id": category.id, "name": "Espresso" }))
        .await
        .assert_redirect();
    app.assert_database_has("article_subcategories", json!({ "name": "Espresso", "active": true }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_edits_a_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [_, shirts] = <[_; 2]>::try_from(categories(&["Mugs", "Shirts"]).await?).unwrap();

    app.put(format!("/admin/article-categories/{}", shirts.id))
        .acting_as(&admin)
        .json(json!({ "name": "T-Shirts", "description": "Cotton", "active": false }))
        .await
        .assert_redirect_to("/admin/article-categories");

    app.assert_database_has(
        "article_categories",
        json!({ "id": shirts.id, "name": "T-Shirts", "description": "Cotton", "position": 2, "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn category_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [_, shirts] = <[_; 2]>::try_from(categories(&["Mugs", "Shirts"]).await?).unwrap();

    app.post("/admin/article-categories")
        .acting_as(&admin)
        .json(json!({ "name": " ", "description": "x".repeat(1001), "active": true }))
        .await
        .assert_invalid(&["name", "description"]);
    app.post("/admin/article-categories")
        .acting_as(&admin)
        .json(json!({ "name": "x".repeat(201), "active": true }))
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/article-categories")
        .acting_as(&admin)
        .json(json!({ "name": "MUGS", "active": true }))
        .await
        .assert_invalid(&["name"]);
    app.put(format!("/admin/article-categories/{}", shirts.id))
        .acting_as(&admin)
        .json(json!({ "name": "mugs", "active": true }))
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("article_categories", 2).await;
    app.assert_database_has("article_categories", json!({ "id": shirts.id, "name": "Shirts" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_category_closes_its_gap(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [a, b, c] = <[_; 3]>::try_from(categories(&["A", "B", "C"]).await?).unwrap();

    app.delete(format!("/admin/article-categories/{}", a.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "A was deleted.")
        .has_count("categories", 2);

    assert_positions(&app, "article_categories", &[(b.id, 1), (c.id, 2)]).await;

    Ok(())
}

#[laravel::test]
async fn a_category_with_subcategories_is_not_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [a, b] = <[_; 2]>::try_from(categories(&["A", "B"]).await?).unwrap();
    subcategories(&a, &["Espresso"]).await?;

    app.delete(format!("/admin/article-categories/{}", a.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["article_category"]);

    assert_positions(&app, "article_categories", &[(a.id, 1), (b.id, 2)]).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_moves_a_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [a, b, c, d] = <[_; 4]>::try_from(categories(&["A", "B", "C", "D"]).await?).unwrap();

    app.put(format!("/admin/article-categories/{}/position", d.id))
        .acting_as(&admin)
        .json(json!({ "position": 2 }))
        .await
        .assert_redirect_to("/admin/article-categories");
    assert_positions(
        &app,
        "article_categories",
        &[(a.id, 1), (d.id, 2), (b.id, 3), (c.id, 4)],
    )
    .await;

    app.put(format!("/admin/article-categories/{}/position", a.id))
        .acting_as(&admin)
        .json(json!({ "position": 99 }))
        .await
        .assert_redirect_to("/admin/article-categories");
    assert_positions(
        &app,
        "article_categories",
        &[(d.id, 1), (b.id, 2), (c.id, 3), (a.id, 4)],
    )
    .await;

    app.put(format!("/admin/article-categories/{}/position", a.id))
        .acting_as(&admin)
        .json(json!({ "position": 0 }))
        .await
        .assert_invalid(&["position"]);
    check_deferred_constraints().await?;

    Ok(())
}

#[laravel::test]
async fn two_categories_never_share_a_position(_app: Application) -> laravel::Result<()> {
    create!(ArticleCategory::factory() { name: "Mugs", position: 1 }).await?;
    create!(ArticleCategory::factory() { name: "Shirts", position: 1 }).await?;

    let error = check_deferred_constraints().await.unwrap_err();
    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn two_subcategories_of_one_category_never_share_a_position(_app: Application) -> laravel::Result<()> {
    let [mugs] = <[_; 1]>::try_from(categories(&["Mugs"]).await?).unwrap();
    subcategories(&mugs, &["Espresso"]).await?;
    create!(ArticleSubcategory::factory() { article_category: &mugs, name: "Latte", position: 1 }).await?;

    let error = check_deferred_constraints().await.unwrap_err();
    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn a_new_subcategory_goes_last_in_its_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let [mugs, shirts] = <[_; 2]>::try_from(categories(&["Mugs", "Shirts"]).await?).unwrap();
    subcategories(&mugs, &["Espresso", "Latte"]).await?;
    store_example_image("jumbo.png").await?;

    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({ "article_category_id": shirts.id, "name": " Polo ", "description": " ", "active": true }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/ArticleCategories/Index")
        .flash("toast", "Polo was created.");
    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({
            "article_category_id": mugs.id,
            "name": "Jumbo",
            "description": "Large",
            "example_image_filename": "jumbo.png",
            "active": false,
        }))
        .await
        .assert_redirect_to("/admin/article-categories");

    app.assert_database_has(
        "article_subcategories",
        json!({ "article_category_id": shirts.id, "name": "Polo", "description": null, "example_image_filename": null, "position": 1 }),
    )
    .await;
    app.assert_database_has(
        "article_subcategories",
        json!({
            "article_category_id": mugs.id,
            "name": "Jumbo",
            "description": "Large",
            "example_image_filename": "jumbo.png",
            "position": 3,
            "active": false,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn subcategory_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let [mugs, shirts] = <[_; 2]>::try_from(categories(&["Mugs", "Shirts"]).await?).unwrap();
    let [espresso] = <[_; 1]>::try_from(subcategories(&mugs, &["Espresso"]).await?).unwrap();

    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({ "article_category_id": null, "name": " ", "description": "x".repeat(1001), "active": true }))
        .await
        .assert_invalid(&["article_category_id", "name", "description"]);
    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({ "article_category_id": shirts.id + 100, "name": "Polo", "active": true }))
        .await
        .assert_invalid(&["article_category_id"]);
    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({ "article_category_id": mugs.id, "name": "ESPRESSO", "active": true }))
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({ "article_category_id": mugs.id, "name": "Jumbo", "example_image_filename": "missing.png", "active": true }))
        .await
        .assert_invalid(&["example_image_filename"]);
    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({ "article_category_id": mugs.id, "name": "Jumbo", "example_image_filename": "../secret.png", "active": true }))
        .await
        .assert_invalid(&["example_image_filename"]);
    app.put(format!("/admin/article-subcategories/{}", espresso.id))
        .acting_as(&admin)
        .json(json!({ "article_category_id": shirts.id + 100, "name": "Espresso", "active": true }))
        .await
        .assert_invalid(&["article_category_id"]);

    app.post("/admin/article-subcategories")
        .acting_as(&admin)
        .json(json!({ "article_category_id": shirts.id, "name": "Espresso", "active": true }))
        .await
        .assert_redirect_to("/admin/article-categories");

    app.assert_database_count("article_subcategories", 2).await;

    Ok(())
}

#[laravel::test]
async fn a_subcategory_moved_to_another_category_goes_last_there(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [mugs, shirts] = <[_; 2]>::try_from(categories(&["Mugs", "Shirts"]).await?).unwrap();
    let [espresso] = <[_; 1]>::try_from(subcategories(&mugs, &["Espresso"]).await?).unwrap();
    let [polo, tank, long] = <[_; 3]>::try_from(subcategories(&shirts, &["Polo", "Tank", "Long"]).await?).unwrap();

    app.put(format!("/admin/article-subcategories/{}", polo.id))
        .acting_as(&admin)
        .json(json!({ "article_category_id": mugs.id, "name": "Polo", "description": "Collared", "active": true }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Polo was saved.");

    app.assert_database_has(
        "article_subcategories",
        json!({ "id": polo.id, "article_category_id": mugs.id, "description": "Collared" }),
    )
    .await;
    assert_positions(
        &app,
        "article_subcategories",
        &[(espresso.id, 1), (polo.id, 2), (tank.id, 1), (long.id, 2)],
    )
    .await;

    app.put(format!("/admin/article-subcategories/{}", tank.id))
        .acting_as(&admin)
        .json(json!({ "article_category_id": shirts.id, "name": "Tank Top", "active": false }))
        .await
        .assert_redirect_to("/admin/article-categories");
    app.assert_database_has(
        "article_subcategories",
        json!({ "id": tank.id, "name": "Tank Top", "position": 1, "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_update_drops_the_replaced_example_image_unless_another_subcategory_shows_it(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let mugs = ArticleCategory::factory().create().await?;
    for name in ["old.png", "new.png", "shared.png"] {
        store_example_image(name).await?;
    }
    let espresso = create!(ArticleSubcategory::factory() {
        article_category: &mugs,
        example_image_filename: "old.png",
    })
    .await?;
    let latte = create!(ArticleSubcategory::factory() {
        article_category: &mugs,
        example_image_filename: "shared.png",
        position: 2,
    })
    .await?;
    create!(ArticleSubcategory::factory() {
        article_category: &mugs,
        example_image_filename: "shared.png",
        position: 3,
    })
    .await?;

    app.put(format!("/admin/article-subcategories/{}", espresso.id))
        .acting_as(&admin)
        .json(json!({ "article_category_id": mugs.id, "name": "Espresso", "example_image_filename": "new.png", "active": true }))
        .await
        .assert_redirect_to("/admin/article-categories");
    app.put(format!("/admin/article-subcategories/{}", latte.id))
        .acting_as(&admin)
        .json(
            json!({ "article_category_id": mugs.id, "name": "Latte", "example_image_filename": null, "active": true }),
        )
        .await
        .assert_redirect_to("/admin/article-categories");

    app.assert_database_has(
        "article_subcategories",
        json!({ "id": latte.id, "example_image_filename": null }),
    )
    .await;
    assert!(!example_image_exists("old.png").await?);
    assert!(example_image_exists("new.png").await?);
    assert!(example_image_exists("shared.png").await?);

    Ok(())
}

#[laravel::test]
async fn deleting_a_subcategory_closes_its_gap_and_drops_its_example_image(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    storage::fake("public")?;
    let shirts = ArticleCategory::factory().create().await?;
    store_example_image("polo.png").await?;
    let polo = create!(ArticleSubcategory::factory() {
        article_category: &shirts,
        name: "Polo",
        example_image_filename: "polo.png",
    })
    .await?;
    let tank = create!(ArticleSubcategory::factory() { article_category: &shirts, position: 2 }).await?;
    let long = create!(ArticleSubcategory::factory() { article_category: &shirts, position: 3 }).await?;

    app.delete(format!("/admin/article-subcategories/{}", polo.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Polo was deleted.")
        .has_count("subcategories", 2);

    assert_positions(&app, "article_subcategories", &[(tank.id, 1), (long.id, 2)]).await;
    assert!(!example_image_exists("polo.png").await?);

    Ok(())
}

#[laravel::test]
async fn a_subcategory_an_article_uses_is_not_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let shirts = ArticleCategory::factory().create().await?;
    let polo = create!(ArticleSubcategory::factory() { article_category: &shirts }).await?;
    create!(SpodArticle::factory() { article_category: &shirts, article_subcategory_id: polo.id }).await?;

    app.delete(format!("/admin/article-subcategories/{}", polo.id))
        .acting_as(&admin)
        .await
        .assert_invalid_messages(&[(
            "article_subcategory",
            "This article subcategory is used by articles and cannot be deleted.",
        )]);

    Ok(())
}

#[laravel::test]
async fn an_administrator_moves_a_subcategory_inside_its_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [mugs, shirts] = <[_; 2]>::try_from(categories(&["Mugs", "Shirts"]).await?).unwrap();
    let [espresso] = <[_; 1]>::try_from(subcategories(&mugs, &["Espresso"]).await?).unwrap();
    let [polo, tank, long] = <[_; 3]>::try_from(subcategories(&shirts, &["Polo", "Tank", "Long"]).await?).unwrap();

    app.put(format!("/admin/article-subcategories/{}/position", long.id))
        .acting_as(&admin)
        .json(json!({ "position": 1 }))
        .await
        .assert_redirect_to("/admin/article-categories");

    assert_positions(
        &app,
        "article_subcategories",
        &[(espresso.id, 1), (long.id, 1), (polo.id, 2), (tank.id, 3)],
    )
    .await;
    check_deferred_constraints().await?;

    Ok(())
}

#[laravel::test]
async fn an_example_image_is_uploaded_before_the_subcategory_is_saved(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let disk = storage::fake("public")?;

    app.post("/admin/article-subcategory-example-images")
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("file", Attachment::fake_image("example.png", 10, 10))
        .await
        .assert_ok();

    let files: Vec<String> = storage::disk("public")?
        .files(ArticleSubcategory::EXAMPLE_IMAGE_FOLDER)
        .try_collect()
        .await?;
    assert_eq!(files.len(), 1);
    disk.assert_exists(&files[0]).await;

    app.post("/admin/article-subcategory-example-images")
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(b"not an image".to_vec(), "example.png"))
        .await
        .assert_invalid(&["file"]);

    Ok(())
}
