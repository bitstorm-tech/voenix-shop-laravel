use laravel::db;
use laravel::prelude::*;

use super::prompt_categories;
use super::prompt_category_positions::PositionInput;
use crate::models::{PromptCategory, PromptSubcategory};

/// Moves a subcategory inside its own category.
pub async fn update(
    mut subcategory: PromptSubcategory,
    Valid(input): Valid<PositionInput>,
) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        PromptCategory::lock_all().await?;
        subcategory.refresh().await?;
        let mut ids = PromptSubcategory::ordered_ids(subcategory.prompt_category_id).await?;
        ids.retain(|&id| id != subcategory.id);
        ids.insert((input.position - 1).min(ids.len()), subcategory.id);
        PromptSubcategory::arrange(ids).await
    })
    .await?;

    Ok(redirect!(prompt_categories::index))
}
