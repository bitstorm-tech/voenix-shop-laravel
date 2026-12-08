use app::models::{OrderItem, SpodArticle, SpodSizeMeasurement, User};
use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

#[laravel::test]
async fn an_email_belongs_to_one_user_however_it_is_cased(_app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "ada@example.com" }).await?;

    let error = create!(User::factory() { email: "Ada@Example.com" }).await.unwrap_err();
    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn an_order_item_has_no_empty_measurement(_app: Application) -> laravel::Result<()> {
    create!(OrderItem::factory() { document_format_margin_bottom_mm: 0 }).await?;

    let error = create!(OrderItem::factory() { print_template_width_mm: 0 })
        .await
        .unwrap_err();
    assert!(db::is_check_violation(&error));

    Ok(())
}

#[laravel::test]
async fn a_size_measurement_names_a_size_and_a_letter(_app: Application) -> laravel::Result<()> {
    let article = SpodArticle::factory().create().await?;
    let measurement = |size_id: i64, name: &'static str| {
        create!(SpodSizeMeasurement {
            spod_article_id: article.id,
            size_id,
            name,
            value_mm: Decimal::from(500),
        })
    };

    for (size_id, name) in [(0, "A"), (1, "")] {
        let error = db::transaction(async |_| measurement(size_id, name).await)
            .await
            .unwrap_err();
        assert!(db::is_check_violation(&error));
    }

    Ok(())
}
