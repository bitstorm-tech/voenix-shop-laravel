use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::url;
use serde_json::json;

use crate::config::services::Operations;
use crate::http::handlers::admin::magic_coin_requests;
use crate::mail::MagicCoinRequestAlert;
use crate::models::{MagicCoinRequest, MagicCoinRequestState, MailKind, OutboxMail, User};

/// What the out-of-coins dialog offers the signed-in customer.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let status = MagicCoinRequest::state_of(user.id).await?;

    Ok(Json(json!({ "status": status })).with_header("cache-control", "no-store"))
}

/// Asks the administrators for more coins once the customer's are used up, and alerts the
/// operations mailbox. A blocked customer, one already waiting, and one with coins left are
/// answered with what the dialog should show instead.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let refusal = db::transaction(async |_| {
        let state = MagicCoinRequest::state_of(user.id).await?;
        if state != MagicCoinRequestState::CanRequest {
            return Ok(Some(state));
        }
        if MagicCoinRequest::has_coins_left(user.id).await? {
            return Ok(Some(MagicCoinRequestState::CoinsAvailable));
        }

        let request = create!(MagicCoinRequest { user_id: user.id }).await?;
        alert_operations(&request, &user).await?;

        Ok(None)
    })
    .await;

    let (status, state) = match refusal {
        Ok(None) => (StatusCode::CREATED, MagicCoinRequestState::Pending),
        Ok(Some(MagicCoinRequestState::Blocked)) => (StatusCode::FORBIDDEN, MagicCoinRequestState::Blocked),
        Ok(Some(state)) => (StatusCode::CONFLICT, state),
        Err(error) if db::is_unique_violation(&error) => (StatusCode::CONFLICT, MagicCoinRequestState::Pending),
        Err(error) => return Err(error),
    };

    Ok((status, Json(json!({ "status": state })))
        .with_header("cache-control", "no-store")
        .into_response())
}

async fn alert_operations(request: &MagicCoinRequest, user: &User) -> laravel::Result<()> {
    let recipients = laravel::config().section::<Operations>().alert_emails();
    if recipients.is_empty() {
        tracing::info!(
            request = request.id,
            "A Magic Coin request was created without OPERATIONS_ALERT_EMAIL configured"
        );
        return Ok(());
    }

    let alert = MagicCoinRequestAlert {
        request_id: request.id,
        user_email: user.email.clone(),
        url: url::route(magic_coin_requests::index, ())?,
    };

    OutboxMail::enqueue(MailKind::MagicCoinRequestAlert, &recipients, None, alert).await
}
