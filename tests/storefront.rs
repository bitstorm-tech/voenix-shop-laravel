use app::models::{
    ArticleCategory, ArticleSubcategory, Mug, MugVariant, Price, Prompt, PromptCategory, SpodAppearance, SpodArticle,
    SpodVariant,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

async fn mug_on_sale(category: &ArticleCategory, name: &str) -> laravel::Result<Mug> {
    let price = create!(Price::factory() { sales_total_input_cents: 1990 }).await?;
    let mug = create!(Mug::factory().complete() {
        name,
        active: true,
        article_category: category,
        price_id: price.id,
    })
    .await?;
    create!(MugVariant::factory() { mug: &mug, name: "White", is_default: true }).await?;

    Ok(mug)
}

async fn spod_article_on_sale(category: &ArticleCategory) -> laravel::Result<SpodArticle> {
    let price = create!(Price::factory() { sales_total_input_cents: 2490 }).await?;
    let article = create!(SpodArticle::factory().measured() {
        name: "Shirt",
        active: true,
        article_category: category,
        price_id: price.id,
    })
    .await?;
    let black = create!(SpodAppearance::factory() { spod_article: &article, color_name: "Black" }).await?;
    create!(SpodVariant::factory() { spod_article: &article, spod_appearance: &black, size_label: "M" }).await?;

    Ok(article)
}

#[laravel::test]
async fn the_home_page_shows_the_visible_styles(app: Application) -> laravel::Result<()> {
    let hidden_category = create!(PromptCategory::factory() { active: false }).await?;
    let visible = create!(Prompt::factory() { title: "Royal portrait" }).await?;
    create!(Prompt::factory() { title: "Switched off", active: false }).await?;
    create!(Prompt::factory() { title: "Archived", archived: true }).await?;
    create!(Prompt::factory() { title: "Hidden category", prompt_category: &hidden_category }).await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Shop/Home")
        .has_count("prompts", 1)
        .first("prompts", |prompt| {
            prompt
                .equals("id", visible.id)
                .equals("title", "Royal portrait")
                .missing("prompt_text")
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn a_style_card_shows_the_price_of_the_style(app: Application) -> laravel::Result<()> {
    let price = create!(Price::factory() { sales_total_input_cents: 490 }).await?;
    create!(Prompt::factory() { title: "Priced", position: 1, price_id: price.id }).await?;
    create!(Prompt::factory() { title: "Free", position: 2 }).await?;

    app.get("/wizard")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("prompts.0.price", 490)
        .equals("prompts.0.regular_price", json!(null))
        .equals("prompts.1.price", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_products_page_lists_what_customers_can_buy(app: Application) -> laravel::Result<()> {
    let category = ArticleCategory::factory().create().await?;
    let hidden_category = create!(ArticleCategory::factory() { active: false }).await?;
    let hidden_subcategory =
        create!(ArticleSubcategory::factory() { article_category: &category, active: false }).await?;
    let mug = mug_on_sale(&category, "Classic").await?;
    let shirt = spod_article_on_sale(&category).await?;
    mug_on_sale(&hidden_category, "In a hidden category").await?;
    let in_hidden_subcategory = mug_on_sale(&category, "In a hidden subcategory").await?;
    update!(Mug::query().filter(Mug::id.eq(in_hidden_subcategory.id)) {
        article_subcategory_id: hidden_subcategory.id,
    })
    .await?;
    create!(Mug::factory() { name: "Inactive" }).await?;
    let sold_out = spod_article_on_sale(&category).await?;
    update!(SpodVariant::query().filter(SpodVariant::spod_article_id.eq(sold_out.id)) { active: false }).await?;

    app.get("/products")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Shop/Products")
        .has_count("articles", 2)
        .first("articles", |article| {
            article
                .equals("article_type", "MUG")
                .equals("id", mug.id)
                .equals("price", 1990)
                .equals("regular_price", json!(null))
                .equals("mug_details.height_mm", 95)
                .has_count("variants", 1)
                .missing("supplier_id")
                .etc()
        })
        .scope("articles.1", |article| {
            article
                .equals("article_type", "SPOD")
                .equals("id", shirt.id)
                .equals("print_frame.left_pct", 35.0)
                .equals("variants.0.name", "Black / M")
                .equals("variants.0.is_default", true)
                .missing("spreadconnect_article_id")
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn a_sold_out_or_unread_variant_is_hidden_and_hands_on_its_default_role(app: Application) -> laravel::Result<()> {
    let category = ArticleCategory::factory().create().await?;
    let shirt = spod_article_on_sale(&category).await?;
    update!(SpodVariant::query().filter(SpodVariant::spod_article_id.eq(shirt.id)) { is_default: true, spod_stock: 0 })
        .await?;
    let black = SpodAppearance::query()
        .filter(SpodAppearance::spod_article_id.eq(shirt.id))
        .first()
        .await?
        .unwrap();
    let in_stock =
        create!(SpodVariant::factory() { spod_article: &shirt, spod_appearance: &black, size_label: "L" }).await?;
    create!(SpodVariant::factory() {
        spod_article: &shirt,
        spod_appearance: &black,
        size_label: "XL",
        spod_stock: None::<i32>,
    })
    .await?;
    let sold_out = spod_article_on_sale(&category).await?;
    update!(SpodVariant::query().filter(SpodVariant::spod_article_id.eq(sold_out.id)) { spod_stock: 0 }).await?;

    app.get("/products")
        .await
        .assert_inertia()
        .has_count("articles", 1)
        .equals("articles.0.id", shirt.id)
        .has_count("articles.0.variants", 1)
        .equals("articles.0.variants.0.id", in_stock.id)
        .equals("articles.0.variants.0.is_default", true);

    Ok(())
}

#[laravel::test]
async fn the_navigation_leads_only_to_visible_articles(app: Application) -> laravel::Result<()> {
    let mugs = create!(ArticleCategory::factory() { name: "Mugs" }).await?;
    let classic = create!(ArticleSubcategory::factory() { article_category: &mugs, name: "Classic" }).await?;
    create!(ArticleCategory::factory() { name: "Empty" }).await?;
    let mug = mug_on_sale(&mugs, "Classic").await?;
    update!(Mug::query().filter(Mug::id.eq(mug.id)) { article_subcategory_id: classic.id }).await?;

    app.get("/products")
        .await
        .assert_inertia()
        .has_count("navigation", 1)
        .equals("navigation.0.name", "Mugs")
        .has_count("navigation.0.subcategories", 1)
        .equals("navigation.0.subcategories.0.name", "Classic");

    Ok(())
}

#[laravel::test]
async fn the_wizard_and_the_editor_get_the_catalog(app: Application) -> laravel::Result<()> {
    let category = ArticleCategory::factory().create().await?;
    mug_on_sale(&category, "Classic").await?;
    Prompt::factory().create().await?;

    app.get("/wizard")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Shop/Wizard")
        .has_count("articles", 1)
        .has_count("prompts", 1);
    for path in ["/editor", "/editor/a-draft-only-the-browser-knows"] {
        app.get(path)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Shop/Editor")
            .has_count("articles", 1);
    }

    Ok(())
}

#[laravel::test]
async fn the_seeded_shop_has_priced_mugs_and_styles(app: Application) {
    app.seed(app::seeders::database).await;

    app.get("/products")
        .await
        .assert_inertia()
        .has_count("articles", 3)
        .equals("articles.0.price", 1490);
    app.get("/wizard")
        .await
        .assert_inertia()
        .has_count("prompts", 3)
        .equals("prompts.0.price", 499);
}

fn without_debug_pages() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

#[laravel::test(app = without_debug_pages)]
async fn failed_shop_reads_are_distinct_from_empty_lists(app: Application) -> laravel::Result<()> {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    for (path, table, list) in [
        ("/products", "mugs", "articles"),
        ("/wizard", "mugs", "articles"),
        ("/wizard", "prompts", "prompts"),
        ("/orders", "orders", "orders"),
    ] {
        let unavailable = Arc::new(AtomicBool::new(true));
        let fail = unavailable.clone();
        let source = format!("from \"{table}\"");
        laravel::db::default_connection()?.before_executing(move |query| {
            if query.sql.contains(&source) && fail.load(Ordering::Relaxed) {
                return Err(laravel::Error::msg("Shop read unavailable"));
            }
            Ok(())
        });
        let first = app.get(path).await;
        let error = first.assert_internal_server_error().assert_inertia();
        error.component("Error").equals("error.status", 500);
        app.get(path)
            .header("x-inertia", "true")
            .header("x-inertia-version", &error.page().version)
            .await
            .assert_internal_server_error()
            .assert_header("x-inertia", "true")
            .assert_inertia()
            .component("Error");
        unavailable.store(false, Ordering::Relaxed);
        app.get(path).await.assert_ok().assert_inertia().has_count(list, 0);
    }
    Ok(())
}
