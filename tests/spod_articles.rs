use app::models::{
    ArticleCategory, ArticleSubcategory, Price, SpodAppearance, SpodArticle, SpodImage, SpodImageRole,
    SpodSizeMeasurement, SpodVariant, Supplier, User, Vat,
};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::storage;
use laravel::testing::prelude::*;

fn price(vat: &Vat, sales_total_cents: i32) -> serde_json::Value {
    json!({
        "purchase_vat_id": vat.id,
        "purchase_calculation_mode": "NET",
        "purchase_active_row": "COST",
        "purchase_price_input_cents": 1000,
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

/// A measured article with one black colour in M and L; M is the default.
async fn synced_article() -> laravel::Result<(SpodArticle, SpodVariant, SpodVariant)> {
    let article = SpodArticle::factory().measured().create().await?;
    let black = create!(SpodAppearance::factory() { spod_article: &article, color_name: "Black" }).await?;
    let medium = create!(SpodVariant::factory() {
        spod_article: &article,
        spod_appearance: &black,
        size_label: "M",
        is_default: true,
    })
    .await?;
    let large =
        create!(SpodVariant::factory() { spod_article: &article, spod_appearance: &black, size_label: "L" }).await?;

    Ok((article, medium, large))
}

#[laravel::test]
async fn only_administrators_manage_spod_articles(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let (article, _, _) = synced_article().await?;

    app.get("/admin/spod-articles")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.get(format!("/admin/spod-articles/{}/edit", article.id))
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.put(format!("/admin/spod-articles/{}", article.id))
        .acting_as(&customer)
        .json(json!({ "active": false }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/spod-articles/{}", article.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.put(format!("/admin/spod-articles/{}/position", article.id))
        .acting_as(&customer)
        .json(json!({ "position": 1 }))
        .await
        .assert_forbidden();
    app.post(format!(
        "/admin/production-destinations/{}/spod-catalog-sync",
        article.production_destination_id
    ))
    .acting_as(&customer)
    .await
    .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_list_shows_articles_in_order_with_picture_price_and_variant_count(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let price = create!(Price::factory() { sales_total_input_cents: 2500 }).await?;
    let (article, medium, _) = synced_article().await?;
    let supplier = Supplier::find_or_fail(article.supplier_id).await?;
    create!(SpodImage {
        spod_appearance_id: medium.spod_appearance_id,
        role: SpodImageRole::Listing,
        position: 1,
        filename: "front.png",
    })
    .await?;
    let mut article = article;
    laravel::model::update!(article {
        price_id: price.id,
        position: 2
    })
    .await?;
    create!(SpodArticle::factory() { name: "First", position: 1 }).await?;

    app.get("/admin/spod-articles")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/SpodArticles/Index")
        .has_count("articles", 2)
        .equals("articles.0.name", "First")
        .equals("articles.0.example_image_filename", serde_json::Value::Null)
        .equals("articles.1.id", article.id)
        .equals("articles.1.example_image_filename", "front.png")
        .equals("articles.1.spod_variants_count", 2)
        .equals("articles.1.supplier.name", supplier.name.as_str())
        .equals("articles.1.price.sales_total.gross", 2500);

    Ok(())
}

#[laravel::test]
async fn the_editor_shows_the_synced_product(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let (article, medium, _) = synced_article().await?;
    create!(SpodSizeMeasurement {
        spod_article_id: article.id,
        size_id: medium.size_id,
        name: "A",
        value_mm: "510.0".parse::<Decimal>().unwrap(),
    })
    .await?;

    app.get(format!("/admin/spod-articles/{}/edit", article.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/SpodArticles/Edit")
        .equals("article.id", article.id)
        .equals("article.print_frame.left_pct", "35.00")
        .equals("article.hotspot", "MEDIUM_FRONT")
        .has_count("article.spod_appearances", 1)
        .equals("article.spod_appearances.0.color_name", "Black")
        .has_count("article.spod_variants", 2)
        .equals("article.size_measurements.0.size", "M")
        .equals("article.size_measurements.0.measurements.0.name", "A")
        .equals("price", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_editor_lists_the_variants_by_colour_position(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let (article, medium, large) = synced_article().await?;
    let white =
        create!(SpodAppearance::factory() { spod_article: &article, color_name: "White", position: -1 }).await?;
    let small =
        create!(SpodVariant::factory() { spod_article: &article, spod_appearance: &white, size_label: "S" }).await?;

    app.get(format!("/admin/spod-articles/{}/edit", article.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("article.spod_variants.0.id", small.id)
        .equals("article.spod_variants.1.id", medium.id)
        .equals("article.spod_variants.2.id", large.id);

    Ok(())
}

#[laravel::test]
async fn an_admin_activates_an_article_with_category_default_and_price(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = create!(Vat::factory() { percent: 19 }).await?;
    let category = ArticleCategory::factory().create().await?;
    let subcategory = create!(ArticleSubcategory::factory() { article_category: &category }).await?;
    let (article, medium, large) = synced_article().await?;

    app.put(format!("/admin/spod-articles/{}", article.id))
        .acting_as(&admin)
        .json(json!({
            "active": true,
            "article_category_id": category.id,
            "article_subcategory_id": subcategory.id,
            "default_variant_id": large.id,
            "price": price(&vat, 2990),
        }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/SpodArticles/Index")
        .flash("toast", format!("{} was saved.", article.name));

    let saved = SpodArticle::find_or_fail(article.id).await?;
    assert!(saved.active);
    assert_eq!(saved.article_subcategory_id, Some(subcategory.id));
    let price = Price::find_or_fail(saved.price_id.unwrap()).await?;
    assert_eq!(price.sales_total_input_cents, 2990);
    assert!(SpodVariant::find_or_fail(large.id).await?.is_default);
    assert!(!SpodVariant::find_or_fail(medium.id).await?.is_default);

    Ok(())
}

#[laravel::test]
async fn an_omitted_active_flag_leaves_an_article_inactive(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let (article, medium, _) = synced_article().await?;

    app.put(format!("/admin/spod-articles/{}", article.id))
        .acting_as(&admin)
        .json(json!({
            "article_category_id": null,
            "article_subcategory_id": null,
            "default_variant_id": medium.id,
        }))
        .await
        .assert_redirect();

    assert!(!SpodArticle::find_or_fail(article.id).await?.active);

    Ok(())
}

#[laravel::test]
async fn an_article_is_activated_only_when_it_can_be_sold(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let vat = create!(Vat::factory() { percent: 19 }).await?;
    let category = ArticleCategory::factory().create().await?;
    let (article, medium, _) = synced_article().await?;
    let unmeasured = SpodArticle::factory().create().await?;
    let missing = create!(SpodArticle::factory().measured() { missing_since: laravel::now() }).await?;
    let other = SpodVariant::factory().create().await?;
    let activate = |default_variant_id: i64| {
        json!({
            "active": true,
            "article_category_id": category.id,
            "article_subcategory_id": null,
            "default_variant_id": default_variant_id,
            "price": price(&vat, 2990),
        })
    };

    app.put(format!("/admin/spod-articles/{}", article.id))
        .acting_as(&admin)
        .json(json!({ "active": true, "article_category_id": null, "default_variant_id": null, "price": null }))
        .await
        .assert_invalid(&["article_category_id", "default_variant_id"]);
    app.put(format!("/admin/spod-articles/{}", article.id))
        .acting_as(&admin)
        .json(activate(other.id))
        .await
        .assert_invalid(&["default_variant_id"]);
    app.put(format!("/admin/spod-articles/{}", article.id))
        .acting_as(&admin)
        .json(json!({
            "active": true,
            "article_category_id": category.id,
            "default_variant_id": medium.id,
            "price": null,
        }))
        .await
        .assert_invalid(&["price"]);
    app.put(format!("/admin/spod-articles/{}", article.id))
        .acting_as(&admin)
        .json(json!({
            "active": true,
            "article_category_id": category.id,
            "default_variant_id": medium.id,
            "price": price(&vat, 0),
        }))
        .await
        .assert_invalid(&["price"]);
    let unmeasured_variant = create!(SpodVariant::factory() { spod_article: &unmeasured }).await?;
    app.put(format!("/admin/spod-articles/{}", unmeasured.id))
        .acting_as(&admin)
        .json(activate(unmeasured_variant.id))
        .await
        .assert_invalid(&["active"]);
    let missing_variant = create!(SpodVariant::factory() { spod_article: &missing }).await?;
    app.put(format!("/admin/spod-articles/{}", missing.id))
        .acting_as(&admin)
        .json(activate(missing_variant.id))
        .await
        .assert_invalid(&["active"]);

    assert!(!SpodArticle::find_or_fail(article.id).await?.active);

    Ok(())
}

#[laravel::test]
async fn deleting_an_article_removes_its_price_and_pictures_and_closes_the_gap(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let disk = storage::fake("public")?;
    let price = Price::factory().create().await?;
    let (article, medium, _) = synced_article().await?;
    let mut article = article;
    laravel::model::update!(article {
        position: 1,
        price_id: price.id,
        size_chart_image_filename: "chart.png",
    })
    .await?;
    let second = create!(SpodArticle::factory() { position: 2 }).await?;
    create!(SpodImage {
        spod_appearance_id: medium.spod_appearance_id,
        role: SpodImageRole::Listing,
        position: 1,
        filename: "front.png",
    })
    .await?;
    disk.put("spod-listing-images/front.png", "png").await?;
    disk.put("spod-size-charts/chart.png", "png").await?;

    let deleted = app
        .delete(format!("/admin/spod-articles/{}?category=1", article.id))
        .acting_as(&admin)
        .await;
    deleted.assert_redirect_to("/admin/spod-articles?category=1");
    app.get("/admin/spod-articles?category=1")
        .acting_as(&admin)
        .with_cookies_from(&deleted)
        .await
        .assert_inertia()
        .flash("toast", format!("{} was deleted.", article.name));

    app.assert_database_missing("spod_articles", json!({ "id": article.id }))
        .await;
    app.assert_database_missing("spod_variants", json!({ "spod_article_id": article.id }))
        .await;
    app.assert_database_missing("prices", json!({ "id": price.id })).await;
    assert_eq!(SpodArticle::find_or_fail(second.id).await?.position, 1);
    disk.assert_missing("spod-listing-images/front.png").await;
    disk.assert_missing("spod-size-charts/chart.png").await;

    Ok(())
}

#[laravel::test]
async fn an_article_moves_to_another_position(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let first = create!(SpodArticle::factory() { position: 1 }).await?;
    let second = create!(SpodArticle::factory() { position: 2 }).await?;

    app.put(format!("/admin/spod-articles/{}/position", second.id))
        .acting_as(&admin)
        .json(json!({ "position": 1 }))
        .await
        .assert_redirect();

    assert_eq!(SpodArticle::find_or_fail(second.id).await?.position, 1);
    assert_eq!(SpodArticle::find_or_fail(first.id).await?.position, 2);

    Ok(())
}
