use laravel::axum::Extension;
use laravel::http::HeaderMap;
use laravel::prelude::*;
use serde_json::Value;

use crate::http::middleware::AdminDispatch;
use crate::models::User;
use crate::support::mcp;

/// One JSON-RPC message from an AI client. Stateless: every message stands on its own, and the
/// tools reach the admin routes with the request's own `Authorization` header.
pub async fn store(
    user: Authenticated<User>,
    Extension(dispatch): Extension<AdminDispatch>,
    headers: HeaderMap,
    Json(message): Json<Value>,
) -> Response {
    let caller = mcp::Caller {
        user_id: user.id,
        headers: &headers,
        dispatch: &dispatch,
    };

    match mcp::answer(&message, &caller).await {
        Some(answer) => Json(answer).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
    .with_header("cache-control", "no-store")
}
