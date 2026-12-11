use laravel::prelude::*;
use serde_json::json;

/// The liveness check of the old shop, kept for monitors that still ask it: like `/up`, it
/// answers without the database.
pub async fn show() -> Response {
    Json(json!({ "status": "ok" }))
        .into_response()
        .with_header("cache-control", "no-store")
}
