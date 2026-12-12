use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::article_categories;
use crate::models::{ArticleCategory, ArticleCategoryPolicy, ArticleSubcategory, User};
use crate::support::constraints;
use crate::support::example_images;

#[laravel::input(fills = ArticleSubcategory)]
#[validate(authorize(ArticleCategoryPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct ArticleSubcategoryInput {
    #[validate(required, label = "category")]
    pub article_category_id: i64,
    #[validate(required, max_length(200))]
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    #[validate(max_length(1000))]
    #[schemars(length(max = 1000))]
    pub description: Option<String>,
    #[validate(max_length(255), label = "example image")]
    #[schemars(length(max = 255))]
    pub example_image_filename: Option<String>,
    #[serde(default = "super::article_categories::active_by_default")]
    pub active: bool,
}

pub async fn store(Valid(input): Valid<ArticleSubcategoryInput>) -> laravel::Result<Redirect> {
    ensure_example_image_is_stored(&input).await?;

    let subcategory = or_taken(
        db::transaction(async |_| {
            lock_categories(input.article_category_id).await?;
            let position = next_position(input.article_category_id).await?;
            create!(ArticleSubcategory { position, ..input }).await
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} was created.", subcategory.name))?;

    Ok(redirect!(article_categories::index))
}

/// A subcategory moved to another category goes last there and leaves no gap behind.
pub async fn update(
    mut subcategory: ArticleSubcategory,
    Valid(input): Valid<ArticleSubcategoryInput>,
) -> laravel::Result<Redirect> {
    ensure_example_image_is_stored(&input).await?;

    let replaced_image = or_taken(
        db::transaction(async |_| {
            lock_categories(input.article_category_id).await?;
            subcategory.refresh().await?;
            let replaced_image = subcategory.example_image_filename.clone();
            let source = subcategory.article_category_id;
            if source == input.article_category_id {
                update!(subcategory { ..input }).await?;
            } else {
                let position = next_position(input.article_category_id).await?;
                update!(subcategory { position, ..input }).await?;
                ArticleSubcategory::arrange(ArticleSubcategory::ordered_ids(source).await?).await?;
            }
            Ok(replaced_image)
        })
        .await,
    )?;
    delete_unused_example_image(replaced_image).await;

    inertia::flash("toast", format!("{} was saved.", subcategory.name))?;

    Ok(redirect!(article_categories::index))
}

pub async fn destroy(user: Authenticated<User>, subcategory: ArticleSubcategory) -> laravel::Result<Redirect> {
    user.authorize(ArticleCategoryPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", subcategory.name);
    let deleted_image = db::transaction(async |_| {
        ArticleCategory::lock_all().await?;
        let Some(subcategory) = subcategory.fresh().await? else {
            return Ok(None);
        };
        let category_id = subcategory.article_category_id;
        let image = subcategory.example_image_filename.clone();
        match subcategory.delete().await {
            Err(error) if constraints::is_foreign_key_violation(&error) => {
                invalid!(article_subcategory => "This article subcategory is used by articles and cannot be deleted.")
            }
            result => result?,
        };
        ArticleSubcategory::arrange(ArticleSubcategory::ordered_ids(category_id).await?).await?;
        Ok(image)
    })
    .await?;
    delete_unused_example_image(deleted_image).await;
    inertia::flash("toast", toast)?;

    Ok(redirect!(article_categories::index))
}

async fn lock_categories(article_category_id: i64) -> laravel::Result<()> {
    if !ArticleCategory::lock_all().await?.contains(&article_category_id) {
        invalid!(article_category_id => "The selected category does not exist.");
    }

    Ok(())
}

async fn next_position(article_category_id: i64) -> laravel::Result<i32> {
    let count = ArticleSubcategory::query()
        .filter(ArticleSubcategory::article_category_id.eq(article_category_id))
        .count()
        .await?;

    Ok(count as i32 + 1)
}

async fn ensure_example_image_is_stored(input: &ArticleSubcategoryInput) -> laravel::Result<()> {
    example_images::ensure_stored(
        ArticleSubcategory::EXAMPLE_IMAGE_FOLDER,
        input.example_image_filename.as_deref(),
    )
    .await
}

async fn delete_unused_example_image(filename: Option<String>) {
    example_images::delete_unused(ArticleSubcategory::EXAMPLE_IMAGE_FOLDER, filename, async |filename| {
        ArticleSubcategory::query()
            .filter(ArticleSubcategory::example_image_filename.eq(filename))
            .exists()
            .await
    })
    .await;
}

// Only a move to another category can break an article's reference: its articles stay in the old one...
fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "An article subcategory with this name already exists in this category.")
        }
        Err(error) if constraints::is_foreign_key_violation(&error) => {
            invalid!(article_category_id => "This article subcategory is used by articles and cannot be moved to another category.")
        }
        result => result,
    }
}
