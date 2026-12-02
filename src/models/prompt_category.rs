use laravel::auth::policy;
use laravel::model::{Faker, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;

use crate::models::User;

/// Groups prompts in the storefront. Categories are shown by `position`, which runs 1..n.
#[model]
pub struct PromptCategory {
    pub id: i64,
    pub name: String,
    pub position: i32,
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PromptCategory {
    /// Locks every category until the transaction ends and answers their ids. Every write that
    /// decides a category or subcategory position locks first, so positions stay 1..n.
    pub async fn lock_all() -> laravel::Result<Vec<i64>> {
        PromptCategory::query()
            .order_by(PromptCategory::id)
            .lock_for_update()
            .pluck(PromptCategory::id)
            .await
    }

    pub async fn ordered_ids() -> laravel::Result<Vec<i64>> {
        PromptCategory::query()
            .order_by(PromptCategory::position)
            .order_by(PromptCategory::id)
            .pluck(PromptCategory::id)
            .await
    }

    /// Numbers the categories 1..n in the order of `ids`.
    pub async fn arrange(ids: Vec<i64>) -> laravel::Result<()> {
        for (position, id) in (1..).zip(ids) {
            update!(PromptCategory::query()
                .filter(PromptCategory::id.eq(id) & PromptCategory::position.ne(position)) {
                position,
            })
            .await?;
        }

        Ok(())
    }
}

pub struct PromptCategoryPolicy;

#[policy]
impl PromptCategoryPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(PromptCategory)]
pub struct PromptCategoryFactory;

impl PromptCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PromptCategory> {
        create!(PromptCategory {
            name: fake.unique().word(),
            position: 1,
            active: true,
        })
    }
}
