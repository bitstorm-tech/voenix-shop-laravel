use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{MagicCoinBalance, MagicCoinRequestBlock, User};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MagicCoinRequestStatus {
    #[default]
    Pending,
    Approved,
    Rejected,
}

/// What the out-of-coins dialog of a signed-in customer offers; it never reveals a coin count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MagicCoinRequestState {
    CanRequest,
    Pending,
    Blocked,
    CoinsAvailable,
}

/// A signed-in customer whose coins ran out asks an administrator for more. A customer waits for
/// at most one decision at a time; an approval credits `granted_coins`, a rejection may block the
/// customer from asking again.
#[model]
pub struct MagicCoinRequest {
    pub id: i64,
    pub user_id: i64,
    #[default]
    pub status: MagicCoinRequestStatus,
    pub granted_coins: Option<i32>,
    #[default]
    pub blocked_user: bool,
    pub decided_by_user_id: Option<i64>,
    pub decided_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "decided_by_user_id")]
    pub decided_by: BelongsTo<Option<User>>,
}

impl MagicCoinRequest {
    /// What the customer may do next, judged without a coin count.
    pub async fn state_of(user_id: i64) -> laravel::Result<MagicCoinRequestState> {
        if MagicCoinRequestBlock::query()
            .filter(MagicCoinRequestBlock::user_id.eq(user_id))
            .exists()
            .await?
        {
            return Ok(MagicCoinRequestState::Blocked);
        }
        let pending = Self::query()
            .filter(Self::user_id.eq(user_id) & Self::status.eq(MagicCoinRequestStatus::Pending))
            .exists()
            .await?;

        Ok(if pending {
            MagicCoinRequestState::Pending
        } else {
            MagicCoinRequestState::CanRequest
        })
    }

    /// Whether a customer who still has coins, or never spent any, would ask for nothing.
    pub async fn has_coins_left(user_id: i64) -> laravel::Result<bool> {
        let balance = MagicCoinBalance::query()
            .filter(MagicCoinBalance::user_id.eq(user_id))
            .lock_for_update()
            .value(MagicCoinBalance::balance)
            .await?;

        Ok(balance.is_none_or(|balance| balance >= MagicCoinBalance::GENERATION_COST))
    }

    pub async fn pending_count() -> laravel::Result<u64> {
        Self::query()
            .filter(Self::status.eq(MagicCoinRequestStatus::Pending))
            .count()
            .await
    }
}

pub struct MagicCoinRequestPolicy;

#[policy]
impl MagicCoinRequestPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(MagicCoinRequest)]
pub struct MagicCoinRequestFactory;

impl MagicCoinRequestFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<MagicCoinRequest> {
        create!(MagicCoinRequest { user: User::factory() })
    }

    pub fn approved(self, granted_coins: i32) -> Self {
        self.state(move |request, _| {
            request
                .status(MagicCoinRequestStatus::Approved)
                .granted_coins(granted_coins)
                .decided_at(laravel::now())
        })
    }

    pub fn rejected(self) -> Self {
        self.state(|request, _| {
            request
                .status(MagicCoinRequestStatus::Rejected)
                .decided_at(laravel::now())
        })
    }
}
