use laravel::prelude::*;
use serde_json::Value;

use crate::config::services::Spod;
use crate::support::production::webhook;

/// The partner's event. The secret in the path is its whole authentication, compared in constant
/// time. Every event it may send is acknowledged with `202`, whatever this shop made of it: the
/// partner would only redeliver what this shop already decided to ignore.
pub async fn store(Params(secret): Params<String>, request: Request) -> laravel::Result<(StatusCode, &'static str)> {
    let expected = laravel::config().section::<Spod>().webhook_secret().map(str::to_owned);
    if !expected.is_some_and(|expected| constant_time_eq::constant_time_eq(expected.as_bytes(), secret.as_bytes())) {
        return Ok((StatusCode::FORBIDDEN, ""));
    }
    let Ok(payload) = request.json::<Value>() else {
        tracing::warn!("A SPOD webhook body could not be read");
        return Ok((StatusCode::ACCEPTED, "[accepted]"));
    };
    if let Some(event) = webhook::parse(&payload) {
        webhook::handle(event).await?;
    }

    Ok((StatusCode::ACCEPTED, "[accepted]"))
}
