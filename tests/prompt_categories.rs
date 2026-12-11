use app::models::{PromptCategory, PromptSubcategory, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn categories(names: &[&str]) -> laravel::Result<Vec<PromptCategory>> {
    let mut categories = Vec::new();
    for (position, name) in (1..).zip(names) {
        categories.push(create!(PromptCategory::factory() { name: *name, position }).await?);
    }
    Ok(categories)
}

async fn subcategories(category: &PromptCategory, names: &[&str]) -> laravel::Result<Vec<PromptSubcategory>> {
    let mut subcategories = Vec::new();
    for (position, name) in (1..).zip(names) {
        subcategories
            .push(create!(PromptSubcategory::factory() { prompt_category: category, name: *name, position }).await?);
    }
    Ok(subcategories)
}

async fn assert_positions(app: &Application, table: &str, rows: &[(i64, i32)]) {
    for (id, position) in rows {
        app.assert_database_has(table, json!({ "id": id, "position": position }))
            .await;
    }
}

#[laravel::test]
async fn only_administrators_manage_prompt_categories(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let category = PromptCategory::factory().create().await?;
    let subcategory = create!(PromptSubcategory::factory() { prompt_category: &category }).await?;

    app.get("/admin/prompt-categories")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/admin/prompt-categories")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/prompt-categories")
        .acting_as(&customer)
        .json(json!({ "name": "Animals", "active": true }))
        .await
        .assert_forbidden();
    app.put(format!("/admin/prompt-categories/{}/position", category.id))
        .acting_as(&customer)
        .json(json!({ "position": 1 }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/prompt-categories/{}", category.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/admin/prompt-subcategories")
        .acting_as(&customer)
        .json(json!({ "prompt_category_id": category.id, "name": "Dogs", "active": true }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/prompt-subcategories/{}", subcategory.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("prompt_categories", 1).await;
    app.assert_database_count("prompt_subcategories", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_categories_and_subcategories_in_order(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(PromptCategory::factory() { name: "Animals", position: 2 }).await?;
    let portraits = create!(PromptCategory::factory() { name: "Portraits", position: 1, active: false }).await?;
    create!(PromptSubcategory::factory() { prompt_category: &portraits, name: "Kids", position: 2 }).await?;
    create!(PromptSubcategory::factory() {
        prompt_category: &portraits,
        name: "Adults",
        description: "Grown-ups",
        position: 1,
    })
    .await?;

    app.get("/admin/prompt-categories")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/PromptCategories/Index")
        .has_count("categories", 2)
        .first("categories", |category| {
            category
                .equals("name", "Portraits")
                .equals("position", 1)
                .equals("active", false)
                .etc()
        })
        .equals("categories.1.name", "Animals")
        .has_count("subcategories", 2)
        .first("subcategories", |subcategory| {
            subcategory
                .equals("prompt_category_id", portraits.id)
                .equals("name", "Adults")
                .equals("description", "Grown-ups")
                .equals("position", 1)
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn a_new_category_goes_last(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    categories(&["Portraits"]).await?;

    app.post("/admin/prompt-categories")
        .acting_as(&admin)
        .json(json!({ "name": " Animals ", "active": false }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/PromptCategories/Index")
        .flash("toast", "Animals was created.");

    app.assert_database_has(
        "prompt_categories",
        json!({ "name": "Animals", "position": 2, "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_renames_a_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [_, animals] = <[_; 2]>::try_from(categories(&["Portraits", "Animals"]).await?).unwrap();

    app.put(format!("/admin/prompt-categories/{}", animals.id))
        .acting_as(&admin)
        .json(json!({ "name": "Pets", "active": false }))
        .await
        .assert_redirect_to("/admin/prompt-categories");

    app.assert_database_has(
        "prompt_categories",
        json!({ "id": animals.id, "name": "Pets", "position": 2, "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn category_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [_, animals] = <[_; 2]>::try_from(categories(&["Portraits", "Animals"]).await?).unwrap();

    app.post("/admin/prompt-categories")
        .acting_as(&admin)
        .json(json!({ "name": " ", "active": true }))
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/prompt-categories")
        .acting_as(&admin)
        .json(json!({ "name": "x".repeat(201), "active": true }))
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/prompt-categories")
        .acting_as(&admin)
        .json(json!({ "name": "PORTRAITS", "active": true }))
        .await
        .assert_invalid(&["name"]);
    app.put(format!("/admin/prompt-categories/{}", animals.id))
        .acting_as(&admin)
        .json(json!({ "name": "portraits", "active": true }))
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("prompt_categories", 2).await;
    app.assert_database_has("prompt_categories", json!({ "id": animals.id, "name": "Animals" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_category_closes_its_gap(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [a, b, c] = <[_; 3]>::try_from(categories(&["A", "B", "C"]).await?).unwrap();

    app.delete(format!("/admin/prompt-categories/{}", a.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "A was deleted.")
        .has_count("categories", 2);

    assert_positions(&app, "prompt_categories", &[(b.id, 1), (c.id, 2)]).await;

    Ok(())
}

#[laravel::test]
async fn a_category_with_subcategories_is_not_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [a, b] = <[_; 2]>::try_from(categories(&["A", "B"]).await?).unwrap();
    subcategories(&a, &["Adults"]).await?;

    app.delete(format!("/admin/prompt-categories/{}", a.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["prompt_category"]);

    assert_positions(&app, "prompt_categories", &[(a.id, 1), (b.id, 2)]).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_moves_a_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [a, b, c, d] = <[_; 4]>::try_from(categories(&["A", "B", "C", "D"]).await?).unwrap();

    app.put(format!("/admin/prompt-categories/{}/position", d.id))
        .acting_as(&admin)
        .json(json!({ "position": 2 }))
        .await
        .assert_redirect_to("/admin/prompt-categories");
    assert_positions(&app, "prompt_categories", &[(a.id, 1), (d.id, 2), (b.id, 3), (c.id, 4)]).await;

    app.put(format!("/admin/prompt-categories/{}/position", a.id))
        .acting_as(&admin)
        .json(json!({ "position": 99 }))
        .await
        .assert_redirect_to("/admin/prompt-categories");
    assert_positions(&app, "prompt_categories", &[(d.id, 1), (b.id, 2), (c.id, 3), (a.id, 4)]).await;

    app.put(format!("/admin/prompt-categories/{}/position", a.id))
        .acting_as(&admin)
        .json(json!({ "position": 0 }))
        .await
        .assert_invalid(&["position"]);

    Ok(())
}

#[laravel::test]
async fn a_new_subcategory_goes_last_in_its_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [portraits, animals] = <[_; 2]>::try_from(categories(&["Portraits", "Animals"]).await?).unwrap();
    subcategories(&portraits, &["Adults", "Kids"]).await?;

    app.post("/admin/prompt-subcategories")
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": animals.id, "name": " Dogs ", "description": " ", "active": true }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/PromptCategories/Index")
        .flash("toast", "Dogs was created.");
    app.post("/admin/prompt-subcategories")
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": portraits.id, "name": "Teens", "description": "13-19", "active": false }))
        .await
        .assert_redirect_to("/admin/prompt-categories");

    app.assert_database_has(
        "prompt_subcategories",
        json!({ "prompt_category_id": animals.id, "name": "Dogs", "description": null, "position": 1 }),
    )
    .await;
    app.assert_database_has(
        "prompt_subcategories",
        json!({ "prompt_category_id": portraits.id, "name": "Teens", "description": "13-19", "position": 3, "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn subcategory_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [portraits, animals] = <[_; 2]>::try_from(categories(&["Portraits", "Animals"]).await?).unwrap();
    let [adults] = <[_; 1]>::try_from(subcategories(&portraits, &["Adults"]).await?).unwrap();

    app.post("/admin/prompt-subcategories")
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": null, "name": " ", "description": "x".repeat(1001), "active": true }))
        .await
        .assert_invalid(&["prompt_category_id", "name", "description"]);
    app.post("/admin/prompt-subcategories")
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": animals.id + 100, "name": "Dogs", "active": true }))
        .await
        .assert_invalid(&["prompt_category_id"]);
    app.post("/admin/prompt-subcategories")
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": portraits.id, "name": "ADULTS", "active": true }))
        .await
        .assert_invalid(&["name"]);
    app.put(format!("/admin/prompt-subcategories/{}", adults.id))
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": animals.id + 100, "name": "Adults", "active": true }))
        .await
        .assert_invalid(&["prompt_category_id"]);

    app.post("/admin/prompt-subcategories")
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": animals.id, "name": "Adults", "active": true }))
        .await
        .assert_redirect_to("/admin/prompt-categories");

    app.assert_database_count("prompt_subcategories", 2).await;

    Ok(())
}

#[laravel::test]
async fn a_subcategory_moved_to_another_category_goes_last_there(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [portraits, animals] = <[_; 2]>::try_from(categories(&["Portraits", "Animals"]).await?).unwrap();
    let [adults] = <[_; 1]>::try_from(subcategories(&portraits, &["Adults"]).await?).unwrap();
    let [dogs, cats, birds] = <[_; 3]>::try_from(subcategories(&animals, &["Dogs", "Cats", "Birds"]).await?).unwrap();

    app.put(format!("/admin/prompt-subcategories/{}", dogs.id))
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": portraits.id, "name": "Dogs", "description": "Good boys", "active": true }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Dogs was saved.");

    app.assert_database_has(
        "prompt_subcategories",
        json!({ "id": dogs.id, "prompt_category_id": portraits.id, "description": "Good boys" }),
    )
    .await;
    assert_positions(
        &app,
        "prompt_subcategories",
        &[(adults.id, 1), (dogs.id, 2), (cats.id, 1), (birds.id, 2)],
    )
    .await;

    app.put(format!("/admin/prompt-subcategories/{}", cats.id))
        .acting_as(&admin)
        .json(json!({ "prompt_category_id": animals.id, "name": "Kittens", "active": false }))
        .await
        .assert_redirect_to("/admin/prompt-categories");
    app.assert_database_has(
        "prompt_subcategories",
        json!({ "id": cats.id, "name": "Kittens", "position": 1, "active": false }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_subcategory_closes_its_gap(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [animals] = <[_; 1]>::try_from(categories(&["Animals"]).await?).unwrap();
    let [dogs, cats, birds] = <[_; 3]>::try_from(subcategories(&animals, &["Dogs", "Cats", "Birds"]).await?).unwrap();

    app.delete(format!("/admin/prompt-subcategories/{}", dogs.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Dogs was deleted.")
        .has_count("subcategories", 2);

    assert_positions(&app, "prompt_subcategories", &[(cats.id, 1), (birds.id, 2)]).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_moves_a_subcategory_inside_its_category(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let [portraits, animals] = <[_; 2]>::try_from(categories(&["Portraits", "Animals"]).await?).unwrap();
    let [adults] = <[_; 1]>::try_from(subcategories(&portraits, &["Adults"]).await?).unwrap();
    let [dogs, cats, birds] = <[_; 3]>::try_from(subcategories(&animals, &["Dogs", "Cats", "Birds"]).await?).unwrap();

    app.put(format!("/admin/prompt-subcategories/{}/position", birds.id))
        .acting_as(&admin)
        .json(json!({ "position": 1 }))
        .await
        .assert_redirect_to("/admin/prompt-categories");

    assert_positions(
        &app,
        "prompt_subcategories",
        &[(adults.id, 1), (birds.id, 1), (dogs.id, 2), (cats.id, 3)],
    )
    .await;

    Ok(())
}
