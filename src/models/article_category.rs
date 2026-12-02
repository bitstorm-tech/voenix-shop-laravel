use laravel::auth::policy;
use laravel::model::{Faker, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;

use crate::models::User;

/// Groups articles in the storefront. Categories are shown by `position`, which runs 1..n.
#[model]
pub struct ArticleCategory {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub position: i32,
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ArticleCategory {
    /// Locks every category until the transaction ends and answers their ids. Every write that
    /// decides a category or subcategory position locks first, so positions stay 1..n.
    pub async fn lock_all() -> laravel::Result<Vec<i64>> {
        ArticleCategory::query()
            .order_by(ArticleCategory::id)
            .lock_for_update()
            .pluck(ArticleCategory::id)
            .await
    }

    pub async fn ordered_ids() -> laravel::Result<Vec<i64>> {
        ArticleCategory::query()
            .order_by(ArticleCategory::position)
            .order_by(ArticleCategory::id)
            .pluck(ArticleCategory::id)
            .await
    }

    /// Numbers the categories 1..n in the order of `ids`.
    pub async fn arrange(ids: Vec<i64>) -> laravel::Result<()> {
        for (position, id) in (1..).zip(ids) {
            update!(ArticleCategory::query()
                .filter(ArticleCategory::id.eq(id) & ArticleCategory::position.ne(position)) {
                position,
            })
            .await?;
        }

        Ok(())
    }
}

pub struct ArticleCategoryPolicy;

#[policy]
impl ArticleCategoryPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(ArticleCategory)]
pub struct ArticleCategoryFactory;

impl ArticleCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ArticleCategory> {
        create!(ArticleCategory {
            name: fake.unique().word(),
            position: 1,
            active: true,
        })
    }
}
