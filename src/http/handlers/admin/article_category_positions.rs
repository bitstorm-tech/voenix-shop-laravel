use laravel::db;
use laravel::prelude::*;

use super::article_categories;
use crate::models::{ArticleCategory, ArticleCategoryPolicy};

/// The 1-based place to move a category or subcategory to; past the end means last.
#[laravel::input]
#[validate(authorize(ArticleCategoryPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PositionInput {
    #[validate(required, min_value(1))]
    #[schemars(range(min = 1))]
    pub position: usize,
}

pub async fn update(category: ArticleCategory, Valid(input): Valid<PositionInput>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        ArticleCategory::lock_all().await?;
        let mut ids = ArticleCategory::ordered_ids().await?;
        ids.retain(|&id| id != category.id);
        ids.insert((input.position - 1).min(ids.len()), category.id);
        ArticleCategory::arrange(ids).await
    })
    .await?;

    Ok(redirect!(article_categories::index))
}
