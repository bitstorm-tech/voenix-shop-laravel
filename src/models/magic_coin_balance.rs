use laravel::db::{self, Condition, values};
use laravel::model::{Faker, IntoCreate, create, factory, model, update};
use laravel::str;
use laravel::time::Timestamp;

/// The Magic Coins of a signed-in customer or of a guest. The row is created on the first spend
/// or grant; until then the owner holds `INITIAL` coins. Balances are never shown to customers.
#[model]
pub struct MagicCoinBalance {
    pub id: i64,
    pub user_id: Option<i64>,
    pub guest_token: Option<String>,
    pub balance: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Who pays for a generation: the signed-in customer, otherwise the guest of the guest cookie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MagicCoinOwner {
    User(i64),
    Guest(String),
}

impl MagicCoinOwner {
    fn condition(&self) -> Condition {
        match self {
            Self::User(user_id) => MagicCoinBalance::user_id.eq(*user_id),
            Self::Guest(token) => MagicCoinBalance::guest_token.eq(token),
        }
    }
}

impl MagicCoinBalance {
    pub const INITIAL: i32 = 10;
    pub const GENERATION_COST: i32 = 1;

    /// The owner's balance, without creating a row.
    pub async fn of(owner: &MagicCoinOwner) -> laravel::Result<i32> {
        let balance = Self::query().filter(owner.condition()).value(Self::balance).await?;

        Ok(balance.unwrap_or(Self::INITIAL))
    }

    /// Deducts one generation in a single conditional update, so concurrent generations can never
    /// spend the same coin twice; `false` when the balance does not cover it.
    pub async fn spend(owner: &MagicCoinOwner) -> laravel::Result<bool> {
        Self::open(owner).await?;
        let spent = update!(Self::query().filter(owner.condition() & Self::balance.ge(Self::GENERATION_COST)) {
            balance -= Self::GENERATION_COST,
        })
        .await?;

        Ok(spent > 0)
    }

    /// Gives back the coin of a generation the provider never delivered.
    pub async fn refund(owner: &MagicCoinOwner) -> laravel::Result<()> {
        update!(Self::query().filter(owner.condition()) {
            balance += Self::GENERATION_COST,
        })
        .await?;

        Ok(())
    }

    /// Credits `amount` coins to a customer and answers the new balance.
    pub async fn grant(user_id: i64, amount: i32) -> laravel::Result<i32> {
        let owner = MagicCoinOwner::User(user_id);
        Self::open(&owner).await?;
        update!(Self::query().filter(owner.condition()) { balance += amount }).await?;

        Self::of(&owner).await
    }

    /// Creates the owner's row with the initial grant unless it exists; safe inside a transaction,
    /// because a concurrent first contact is ignored rather than raised.
    async fn open(owner: &MagicCoinOwner) -> laravel::Result<()> {
        let (user_id, guest_token) = match owner {
            MagicCoinOwner::User(user_id) => (Some(*user_id), None),
            MagicCoinOwner::Guest(token) => (None, Some(token.clone())),
        };
        let now = laravel::now();
        db::table("magic_coin_balances")
            .insert_or_ignore([values! {
                user_id: user_id,
                guest_token: guest_token,
                balance: Self::INITIAL,
                created_at: now.clone(),
                updated_at: now,
            }])
            .await?;

        Ok(())
    }
}

#[factory(MagicCoinBalance)]
pub struct MagicCoinBalanceFactory;

impl MagicCoinBalanceFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<MagicCoinBalance> {
        create!(MagicCoinBalance {
            guest_token: str::random(40),
            balance: MagicCoinBalance::INITIAL,
        })
    }
}
