use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::prompt_categories;
use crate::models::{PromptCategory, PromptCategoryPolicy, PromptSubcategory, User};
use crate::support::constraints;

#[laravel::input(fills = PromptSubcategory)]
#[validate(authorize(PromptCategoryPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PromptSubcategoryInput {
    #[validate(required, label = "category")]
    pub prompt_category_id: i64,
    #[validate(required, max_length(200))]
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    #[validate(max_length(1000))]
    #[schemars(length(max = 1000))]
    pub description: Option<String>,
    pub active: bool,
}

pub async fn store(Valid(input): Valid<PromptSubcategoryInput>) -> laravel::Result<Redirect> {
    let subcategory = or_taken(
        db::transaction(async |_| {
            lock_categories(input.prompt_category_id).await?;
            let position = next_position(input.prompt_category_id).await?;
            create!(PromptSubcategory { position, ..input }).await
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} was created.", subcategory.name))?;

    Ok(redirect!(prompt_categories::index))
}

/// A subcategory moved to another category goes last there and leaves no gap behind.
pub async fn update(
    mut subcategory: PromptSubcategory,
    Valid(input): Valid<PromptSubcategoryInput>,
) -> laravel::Result<Redirect> {
    or_taken(
        db::transaction(async |_| {
            lock_categories(input.prompt_category_id).await?;
            subcategory.refresh().await?;
            let source = subcategory.prompt_category_id;
            if source == input.prompt_category_id {
                return update!(subcategory { ..input }).await;
            }

            let position = next_position(input.prompt_category_id).await?;
            update!(subcategory { position, ..input }).await?;
            PromptSubcategory::arrange(PromptSubcategory::ordered_ids(source).await?).await
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} was saved.", subcategory.name))?;

    Ok(redirect!(prompt_categories::index))
}

pub async fn destroy(user: Authenticated<User>, subcategory: PromptSubcategory) -> laravel::Result<Redirect> {
    user.authorize(PromptCategoryPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", subcategory.name);
    db::transaction(async |_| {
        PromptCategory::lock_all().await?;
        let Some(subcategory) = subcategory.fresh().await? else {
            return Ok(());
        };
        let category_id = subcategory.prompt_category_id;
        match subcategory.delete().await {
            Err(error) if constraints::is_foreign_key_violation(&error) => {
                invalid!(prompt_subcategory => "This prompt subcategory is used by prompts and cannot be deleted.")
            }
            result => result?,
        };
        PromptSubcategory::arrange(PromptSubcategory::ordered_ids(category_id).await?).await
    })
    .await?;
    inertia::flash("toast", toast)?;

    Ok(redirect!(prompt_categories::index))
}

async fn lock_categories(prompt_category_id: i64) -> laravel::Result<()> {
    if !PromptCategory::lock_all().await?.contains(&prompt_category_id) {
        invalid!(prompt_category_id => "The selected category does not exist.");
    }

    Ok(())
}

async fn next_position(prompt_category_id: i64) -> laravel::Result<i32> {
    let count = PromptSubcategory::query()
        .filter(PromptSubcategory::prompt_category_id.eq(prompt_category_id))
        .count()
        .await?;

    Ok(count as i32 + 1)
}

// Only a move to another category can break a prompt's reference: its prompts stay in the old one...
fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "A prompt subcategory with this name already exists in this category.")
        }
        Err(error) if constraints::is_foreign_key_violation(&error) => {
            invalid!(prompt_category_id => "This prompt subcategory is used by prompts and cannot be moved to another category.")
        }
        result => result,
    }
}
