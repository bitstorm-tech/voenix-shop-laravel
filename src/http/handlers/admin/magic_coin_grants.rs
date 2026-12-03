use laravel::db;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::admin::magic_coin_request_approvals::notify_granted;
use crate::http::handlers::admin::magic_coin_requests;
use crate::models::{MagicCoinBalance, MagicCoinRequest, MagicCoinRequestPolicy, MagicCoinRequestStatus, User};

#[laravel::input]
#[validate(authorize(MagicCoinRequestPolicy::manage))]
pub struct Grant {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, between(1, 1000))]
    pub amount: i32,
}

/// Credits coins to any customer, whether or not they asked; a request still waiting counts as
/// approved by it.
pub async fn store(Authenticated(admin): Authenticated<User>, Valid(grant): Valid<Grant>) -> laravel::Result<Redirect> {
    let Some(user) = User::first_where(User::email.eq(&grant.email)).await? else {
        invalid!(email => "No account uses this email address.");
    };

    let balance = db::transaction(async |_| {
        let balance = MagicCoinBalance::grant(user.id, grant.amount).await?;
        update!(MagicCoinRequest::query().filter(
            MagicCoinRequest::user_id.eq(user.id) & MagicCoinRequest::status.eq(MagicCoinRequestStatus::Pending)
        ) {
            status: MagicCoinRequestStatus::Approved,
            granted_coins: grant.amount,
            decided_by_user_id: admin.id,
            decided_at: laravel::now(),
        })
        .await?;
        notify_granted(&user).await?;

        Ok(balance)
    })
    .await?;

    inertia::flash(
        "toast",
        format!(
            "Added {} Magic Coins to {} (new balance: {balance}).",
            grant.amount, user.email
        ),
    )?;

    Ok(redirect!(magic_coin_requests::index))
}
