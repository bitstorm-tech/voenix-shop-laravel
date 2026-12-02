use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::PromptSlot;

/// One way to fill a prompt slot. A variant never changes its slot.
#[model]
pub struct PromptSlotVariant {
    pub id: i64,
    pub prompt_slot_id: i64,
    pub name: String,
    pub prompt: String,
    pub description: Option<String>,
    pub llm: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub prompt_slot: BelongsTo<PromptSlot>,
}

#[factory(PromptSlotVariant)]
pub struct PromptSlotVariantFactory;

impl PromptSlotVariantFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PromptSlotVariant> {
        create!(PromptSlotVariant {
            prompt_slot: PromptSlot::factory(),
            name: fake.unique().word(),
            prompt: fake.sentence(),
        })
    }
}
