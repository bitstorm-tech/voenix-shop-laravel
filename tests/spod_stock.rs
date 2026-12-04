use app::models::{ProductionDestination, SpodArticle, SpodVariant};
use app::support::spod::stock;
use laravel::http::client::{self, Request};
use laravel::model::create;
use laravel::testing::prelude::*;

const STOCK: &str = "rest.spod-staging.com/stock*";

async fn variant(article: &SpodArticle, sku: &str) -> laravel::Result<SpodVariant> {
    create!(SpodVariant::factory() { spod_article: article, sku }).await
}

async fn stock_of(variant: &SpodVariant) -> laravel::Result<Option<i32>> {
    Ok(SpodVariant::find_or_fail(variant.id).await?.spod_stock)
}

#[laravel::test]
async fn a_complete_listing_sells_out_what_it_lacks(_app: Application) -> laravel::Result<()> {
    let article = SpodArticle::factory().create().await?;
    let listed = variant(&article, "SKU-M").await?;
    let unlisted = variant(&article, "SKU-L").await?;
    let other_destination = create!(ProductionDestination::factory().spod() { secret: "other" }).await?;
    let elsewhere = create!(SpodArticle::factory() { production_destination: &other_destination }).await?;
    let elsewhere = variant(&elsewhere, "SKU-L").await?;
    let _http = client::fake()
        .with(STOCK, |request: &Request| {
            if request.has_header("X-SPOD-ACCESS-TOKEN", "other") {
                json!({ "items": { "SKU-L": 3 }, "count": 1 })
            } else {
                json!({ "items": { "SKU-M": 5 }, "count": 1 })
            }
        })
        .prevent_stray_requests();

    stock::scan().await?;

    assert_eq!(stock_of(&listed).await?, Some(5));
    assert_eq!(stock_of(&unlisted).await?, Some(0));
    assert_eq!(stock_of(&elsewhere).await?, Some(3));

    Ok(())
}

#[laravel::test]
async fn an_incomplete_or_unanswered_listing_sells_out_nothing(_app: Application) -> laravel::Result<()> {
    let article = SpodArticle::factory().create().await?;
    let listed = variant(&article, "SKU-M").await?;
    let unlisted = variant(&article, "SKU-L").await?;

    let _http = client::fake()
        .with(STOCK, json!({ "items": { "SKU-M": 5 }, "count": 2 }))
        .prevent_stray_requests();
    stock::scan().await?;

    assert_eq!(stock_of(&listed).await?, Some(5));
    assert_eq!(stock_of(&unlisted).await?, Some(10), "the factory's stock stays");

    let _http = client::fake().with(STOCK, 503).prevent_stray_requests();
    stock::scan().await?;

    assert_eq!(stock_of(&listed).await?, Some(5));

    Ok(())
}
