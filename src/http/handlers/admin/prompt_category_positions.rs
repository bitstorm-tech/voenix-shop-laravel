use laravel::db;
use laravel::prelude::*;

use super::prompt_categories;
use crate::models::{PromptCategory, PromptCategoryPolicy};

/// The 1-based place to move a category or subcategory to; past the end means last.
#[laravel::input]
#[validate(authorize(PromptCategoryPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PositionInput {
    #[validate(required, min_value(1))]
    #[schemars(range(min = 1))]
    pub position: usize,
}

pub async fn update(category: PromptCategory, Valid(input): Valid<PositionInput>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        PromptCategory::lock_all().await?;
        let mut ids = PromptCategory::ordered_ids().await?;
        ids.retain(|&id| id != category.id);
        ids.insert((input.position - 1).min(ids.len()), category.id);
        PromptCategory::arrange(ids).await
    })
    .await?;

    Ok(redirect!(prompt_categories::index))
}
