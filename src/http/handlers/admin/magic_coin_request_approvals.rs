use laravel::db;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;

use crate::http::handlers::admin::magic_coin_requests;
use crate::http::handlers::products;
use crate::mail::MagicCoinsGranted;
use crate::models::{
    MagicCoinBalance, MagicCoinRequest, MagicCoinRequestPolicy, MagicCoinRequestStatus, MailKind, OutboxMail, User,
};

#[laravel::input]
#[validate(authorize(MagicCoinRequestPolicy::manage))]
pub struct Approval {
    #[validate(required, between(1, 1000))]
    pub amount: i32,
}

/// Credits the coins and tells the customer, without naming how many.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    request: MagicCoinRequest,
    Valid(approval): Valid<Approval>,
) -> laravel::Result<Redirect> {
    let (user, balance) = db::transaction(async |_| {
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
            status: MagicCoinRequestStatus::Approved,
            granted_coins: approval.amount,
            decided_by_user_id: admin.id,
            decided_at: laravel::now(),
        })
        .await?;
        let balance = MagicCoinBalance::grant(request.user_id, approval.amount).await?;
        let user = request.user.clone();
        notify_granted(&user).await?;

        Ok((user, balance))
    })
    .await?;

    inertia::flash(
        "toast",
        format!(
            "Added {} Magic Coins to {} (new balance: {balance}).",
            approval.amount, user.email
        ),
    )?;

    Ok(redirect!(magic_coin_requests::index))
}

pub async fn notify_granted(user: &User) -> laravel::Result<()> {
    let url = url::route(products::index, ())?;

    OutboxMail::enqueue(
        MailKind::MagicCoinsGranted,
        &[user.email.as_str()],
        None,
        MagicCoinsGranted { url },
    )
    .await
}
