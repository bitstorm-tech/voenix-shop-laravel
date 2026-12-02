use laravel::auth::policy;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// A part a prompt is composed of, such as its subject or background. Slots are shown, and their
/// variants composed, by `position`; a new slot goes last and there is no reordering.
#[model]
pub struct PromptSlot {
    pub id: i64,
    pub name: String,
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PromptSlot {
    /// Locks every slot until the transaction ends and answers the position behind the last one.
    pub async fn lock_next_position() -> laravel::Result<i32> {
        let positions = PromptSlot::query()
            .order_by(PromptSlot::position)
            .lock_for_update()
            .pluck(PromptSlot::position)
            .await?;

        Ok(positions.last().map_or(1, |last| last + 1))
    }
}

pub struct PromptSlotPolicy;

#[policy]
impl PromptSlotPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(PromptSlot)]
pub struct PromptSlotFactory;

impl PromptSlotFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PromptSlot> {
        create!(PromptSlot {
            name: fake.unique().word(),
            position: 1,
        })
    }
}
