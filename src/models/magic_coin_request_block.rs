use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// A customer an administrator barred from asking for Magic Coins again, until unblocked.
#[model]
pub struct MagicCoinRequestBlock {
    pub id: i64,
    pub user_id: i64,
    pub blocked_by_user_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "blocked_by_user_id")]
    pub blocked_by: BelongsTo<Option<User>>,
}

#[factory(MagicCoinRequestBlock)]
pub struct MagicCoinRequestBlockFactory;

impl MagicCoinRequestBlockFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<MagicCoinRequestBlock> {
        create!(MagicCoinRequestBlock { user: User::factory() })
    }
}
