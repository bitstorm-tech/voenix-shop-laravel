use laravel::db;
use laravel::prelude::*;

use super::spod_articles;
use crate::models::{SpodArticle, SpodArticlePolicy};

/// The 1-based place to move an article to; past the end means last.
#[laravel::input]
#[validate(authorize(SpodArticlePolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PositionInput {
    #[validate(required, min_value(1))]
    #[schemars(range(min = 1))]
    pub position: usize,
}

pub async fn update(article: SpodArticle, Valid(input): Valid<PositionInput>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        let mut ids = SpodArticle::lock_order().await?;
        ids.retain(|&id| id != article.id);
        ids.insert((input.position - 1).min(ids.len()), article.id);
        SpodArticle::arrange(ids).await
    })
    .await?;

    Ok(redirect!(spod_articles::index))
}
