use laravel::db;
use laravel::prelude::*;
use serde_json::json;

use crate::support::logging::error_details;

/// The container's health check: unlike `/up`, it fails while the database cannot answer.
pub async fn show() -> Response {
    let answered = tokio::time::timeout(std::time::Duration::from_secs(2), db::query!("SELECT 1").statement()).await;

    let (status, body) = match answered {
        Ok(Ok(_)) => (StatusCode::OK, json!({ "status": "ready" })),
        Ok(Err(error)) => {
            tracing::warn!(error = error_details(&error), "readiness check failed");
            (StatusCode::SERVICE_UNAVAILABLE, json!({ "status": "unavailable" }))
        }
        Err(_) => {
            tracing::warn!("readiness check timed out");
            (StatusCode::SERVICE_UNAVAILABLE, json!({ "status": "unavailable" }))
        }
    };

    (status, Json(body))
        .into_response()
        .with_header("cache-control", "no-store")
}
