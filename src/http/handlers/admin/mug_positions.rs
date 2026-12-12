use laravel::db;
use laravel::prelude::*;

use super::mugs;
use crate::models::{Mug, MugPolicy};

/// The 1-based place to move a mug to; past the end means last.
#[laravel::input]
#[validate(authorize(MugPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PositionInput {
    #[validate(required, min_value(1))]
    #[schemars(range(min = 1))]
    pub position: usize,
}

pub async fn update(mug: Mug, Valid(input): Valid<PositionInput>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        let mut ids = Mug::lock_order().await?;
        ids.retain(|&id| id != mug.id);
        ids.insert((input.position - 1).min(ids.len()), mug.id);
        Mug::arrange(ids).await
    })
    .await?;

    Ok(redirect!(mugs::index))
}
