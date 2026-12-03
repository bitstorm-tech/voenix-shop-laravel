use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::magic_coin_requests;
use crate::models::{MagicCoinRequestBlock, MagicCoinRequestPolicy, User};

/// Lets the customer ask for Magic Coins again.
pub async fn destroy(user: Authenticated<User>, block: MagicCoinRequestBlock) -> laravel::Result<Redirect> {
    user.authorize(MagicCoinRequestPolicy::manage, ()).await?;

    let blocked = User::find_or_fail(block.user_id).await?;
    block.delete().await?;
    inertia::flash("toast", format!("{} can request Magic Coins again.", blocked.email))?;

    Ok(redirect!(magic_coin_requests::index))
}
