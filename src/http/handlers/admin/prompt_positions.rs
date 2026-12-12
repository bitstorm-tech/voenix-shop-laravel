use laravel::db;
use laravel::prelude::*;

use super::prompts;
use crate::models::{Prompt, PromptPolicy};

/// The 1-based place to move a prompt to; past the end means last.
#[laravel::input]
#[validate(authorize(PromptPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PositionInput {
    #[validate(required, min_value(1))]
    #[schemars(range(min = 1))]
    pub position: usize,
}

pub async fn update(prompt: Prompt, Valid(input): Valid<PositionInput>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        let mut ids = Prompt::lock_order().await?;
        ids.retain(|&id| id != prompt.id);
        ids.insert((input.position - 1).min(ids.len()), prompt.id);
        Prompt::arrange(ids).await
    })
    .await?;

    Ok(redirect!(prompts::index))
}
