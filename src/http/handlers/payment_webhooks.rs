use laravel::prelude::*;

use crate::config::services::Mollie;
use crate::models::{Payment, PaymentCause};
use crate::support::{mollie, payments};

/// Mollie posts only the payment id, form-encoded; the status is always read back from Mollie.
#[laravel::input]
#[validate(anyone)]
pub struct WebhookCall {
    pub id: Option<String>,
}

/// Mollie's report that a payment changed. The secret in the path is the only proof the call comes
/// from Mollie, compared in constant time. A payment the shop does not know is acknowledged, so
/// Mollie stops retrying; one Mollie cannot describe is a 502, so it retries.
pub async fn store(Params(secret): Params<String>, Valid(call): Valid<WebhookCall>) -> laravel::Result<StatusCode> {
    let expected = laravel::config()
        .section::<Mollie>()
        .webhook_secret()
        .map(str::to_owned);
    if !expected.is_some_and(|expected| constant_time_eq::constant_time_eq(expected.as_bytes(), secret.as_bytes())) {
        return Ok(StatusCode::FORBIDDEN);
    }
    let Some(mollie_payment_id) = call.id.filter(|id| !id.trim().is_empty()) else {
        return Ok(StatusCode::BAD_REQUEST);
    };
    let Some(stored) = Payment::first_where(Payment::mollie_payment_id.eq(&mollie_payment_id)).await? else {
        tracing::warn!("Mollie reported a payment the shop does not know");
        return Ok(StatusCode::OK);
    };
    let Some(reported) = mollie::find(&stored.mollie_payment_id).await else {
        return Ok(StatusCode::BAD_GATEWAY);
    };
    payments::apply_reported(&stored, &reported, PaymentCause::Webhook).await?;

    Ok(StatusCode::OK)
}
