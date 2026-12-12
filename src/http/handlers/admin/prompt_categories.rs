use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{PromptCategory, PromptCategoryPolicy, PromptSubcategory, User};
use crate::support::constraints;

#[laravel::input(fills = PromptCategory)]
#[validate(authorize(PromptCategoryPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PromptCategoryInput {
    #[validate(required, max_length(200))]
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    pub active: bool,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PromptCategoryPolicy::manage, ()).await?;

    let categories = PromptCategory::query()
        .order_by(PromptCategory::position)
        .order_by(PromptCategory::id)
        .get()
        .await?;
    let subcategories = PromptSubcategory::query()
        .order_by(PromptSubcategory::position)
        .order_by(PromptSubcategory::id)
        .get()
        .await?;

    head::merge(Head::new().title("Prompt Categories"));

    Ok(inertia::render(
        "Admin/PromptCategories/Index",
        props! { categories, subcategories },
    ))
}

pub async fn store(Valid(input): Valid<PromptCategoryInput>) -> laravel::Result<Redirect> {
    let category = or_taken(
        db::transaction(async |_| {
            let position = PromptCategory::lock_all().await?.len() as i32 + 1;
            create!(PromptCategory { position, ..input }).await
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} was created.", category.name))?;

    Ok(redirect!(index))
}

pub async fn update(
    mut category: PromptCategory,
    Valid(input): Valid<PromptCategoryInput>,
) -> laravel::Result<Redirect> {
    or_taken(update!(category { ..input }).await)?;

    inertia::flash("toast", format!("{} was saved.", category.name))?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, category: PromptCategory) -> laravel::Result<Redirect> {
    user.authorize(PromptCategoryPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", category.name);
    let deleted = db::transaction(async |_| {
        PromptCategory::lock_all().await?;
        category.delete().await?;
        PromptCategory::arrange(PromptCategory::ordered_ids().await?).await
    })
    .await;
    match deleted {
        Err(error) if constraints::is_foreign_key_violation(&error) => invalid!(
            prompt_category => "This prompt category still has subcategories or prompts and cannot be deleted."
        ),
        result => result?,
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}

fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "A prompt category with this name already exists.")
        }
        result => result,
    }
}
