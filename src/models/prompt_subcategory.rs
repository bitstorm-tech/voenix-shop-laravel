use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::time::Timestamp;

use crate::models::PromptCategory;

/// A subdivision of a prompt category. `position` runs 1..n inside its category.
#[model]
pub struct PromptSubcategory {
    pub id: i64,
    pub prompt_category_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub position: i32,
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub prompt_category: BelongsTo<PromptCategory>,
}

impl PromptSubcategory {
    pub async fn ordered_ids(prompt_category_id: i64) -> laravel::Result<Vec<i64>> {
        PromptSubcategory::query()
            .filter(PromptSubcategory::prompt_category_id.eq(prompt_category_id))
            .order_by(PromptSubcategory::position)
            .order_by(PromptSubcategory::id)
            .pluck(PromptSubcategory::id)
            .await
    }

    /// Numbers the subcategories 1..n in the order of `ids`.
    pub async fn arrange(ids: Vec<i64>) -> laravel::Result<()> {
        for (position, id) in (1..).zip(ids) {
            update!(PromptSubcategory::query()
                .filter(PromptSubcategory::id.eq(id) & PromptSubcategory::position.ne(position)) {
                position,
            })
            .await?;
        }

        Ok(())
    }
}

#[factory(PromptSubcategory)]
pub struct PromptSubcategoryFactory;

impl PromptSubcategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PromptSubcategory> {
        create!(PromptSubcategory {
            prompt_category: PromptCategory::factory(),
            name: fake.unique().word(),
            position: 1,
            active: true,
        })
    }
}
