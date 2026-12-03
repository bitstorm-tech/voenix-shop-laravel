use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::admin::magic_coin_requests;
use crate::models::{MagicCoinRequest, MagicCoinRequestBlock, MagicCoinRequestPolicy, MagicCoinRequestStatus, User};

#[laravel::input]
#[validate(authorize(MagicCoinRequestPolicy::manage))]
pub struct Rejection {
    #[serde(default)]
    pub block_user: bool,
}

/// Turns the request down without telling the customer; blocking bars any further request.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    request: MagicCoinRequest,
    Valid(rejection): Valid<Rejection>,
) -> laravel::Result<Redirect> {
    let user = db::transaction(async |_| {
        let mut request = MagicCoinRequest::query()
            .with(MagicCoinRequest::user)
            .filter(MagicCoinRequest::id.eq(request.id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if request.status != MagicCoinRequestStatus::Pending {
            invalid!(request => "This request has already been decided.");
        }

        update!(request {
            status: MagicCoinRequestStatus::Rejected,
            blocked_user: rejection.block_user,
            decided_by_user_id: admin.id,
            decided_at: laravel::now(),
        })
        .await?;
        if rejection.block_user {
            MagicCoinRequestBlock::first_or_create(
                MagicCoinRequestBlock::user_id.eq(request.user_id),
                create!(MagicCoinRequestBlock {
                    blocked_by_user_id: admin.id,
                    ..
                }),
            )
            .await?;
        }

        Ok(request.user.clone())
    })
    .await?;

    let toast = if rejection.block_user {
        format!("{} was rejected and can no longer request Magic Coins.", user.email)
    } else {
        format!("{} was rejected without blocking future requests.", user.email)
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(magic_coin_requests::index))
}
