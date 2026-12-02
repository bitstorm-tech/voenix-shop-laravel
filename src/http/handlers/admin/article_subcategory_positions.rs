use laravel::db;
use laravel::prelude::*;

use super::article_categories;
use super::article_category_positions::PositionInput;
use crate::models::{ArticleCategory, ArticleSubcategory};

/// Moves a subcategory inside its own category.
pub async fn update(
    mut subcategory: ArticleSubcategory,
    Valid(input): Valid<PositionInput>,
) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        ArticleCategory::lock_all().await?;
        subcategory.refresh().await?;
        let mut ids = ArticleSubcategory::ordered_ids(subcategory.article_category_id).await?;
        ids.retain(|&id| id != subcategory.id);
        ids.insert((input.position - 1).min(ids.len()), subcategory.id);
        ArticleSubcategory::arrange(ids).await
    })
    .await?;

    Ok(redirect!(article_categories::index))
}
