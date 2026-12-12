use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{ArticleCategory, ArticleCategoryPolicy, ArticleSubcategory, User};
use crate::support::constraints;

#[laravel::input(fills = ArticleCategory)]
#[validate(authorize(ArticleCategoryPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct ArticleCategoryInput {
    #[validate(required, max_length(200))]
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    #[validate(max_length(1000))]
    #[schemars(length(max = 1000))]
    pub description: Option<String>,
    #[serde(default = "active_by_default")]
    pub active: bool,
}

/// A client that leaves the flag out gets a visible category, as in the source.
pub(super) const fn active_by_default() -> bool {
    true
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(ArticleCategoryPolicy::manage, ()).await?;

    let categories = ArticleCategory::query()
        .order_by(ArticleCategory::position)
        .order_by(ArticleCategory::id)
        .get()
        .await?;
    let subcategories = ArticleSubcategory::query()
        .order_by(ArticleSubcategory::position)
        .order_by(ArticleSubcategory::id)
        .get()
        .await?;

    head::merge(Head::new().title("Article Categories"));

    Ok(inertia::render(
        "Admin/ArticleCategories/Index",
        props! { categories, subcategories },
    ))
}

pub async fn store(Valid(input): Valid<ArticleCategoryInput>) -> laravel::Result<Redirect> {
    let category = or_taken(
        db::transaction(async |_| {
            let position = ArticleCategory::lock_all().await?.len() as i32 + 1;
            create!(ArticleCategory { position, ..input }).await
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} was created.", category.name))?;

    Ok(redirect!(index))
}

pub async fn update(
    mut category: ArticleCategory,
    Valid(input): Valid<ArticleCategoryInput>,
) -> laravel::Result<Redirect> {
    or_taken(update!(category { ..input }).await)?;

    inertia::flash("toast", format!("{} was saved.", category.name))?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, category: ArticleCategory) -> laravel::Result<Redirect> {
    user.authorize(ArticleCategoryPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", category.name);
    let deleted = db::transaction(async |_| {
        ArticleCategory::lock_all().await?;
        category.delete().await?;
        ArticleCategory::arrange(ArticleCategory::ordered_ids().await?).await
    })
    .await;
    match deleted {
        Err(error) if constraints::is_foreign_key_violation(&error) => invalid!(
            article_category => "This article category still has subcategories or articles and cannot be deleted."
        ),
        result => result?,
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}

fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "An article category with this name already exists.")
        }
        result => result,
    }
}
