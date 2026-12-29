use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::http::header;
use laravel::prelude::*;

use crate::models::{AccessToken, User};

/// Authenticates a request by its `Authorization: Bearer vnx_…` header alone. The admin's role is
/// read on every use, so a token of a user who lost it stops working at once.
#[singleton]
pub struct AccessTokens;

impl RequestGuard for AccessTokens {
    type User = User;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<User>> {
        let token = match request.bearer_token() {
            Some(plain) => AccessToken::find_by_plain(plain).await?,
            None => None,
        };
        let Some(token) = token else {
            tracing::warn!("Request refused: invalid or revoked access token");
            return Err(laravel::abort_with(401, "Invalid access token."));
        };

        let user = User::find_or_fail(token.user_id).await?;
        if !user.is_admin {
            tracing::warn!(
                user_id = user.id,
                "Request refused: access token of a user who is no admin"
            );
            return Err(laravel::abort_with(403, "Admin access required."));
        }
        token.mark_used().await?;

        Ok(Some(user))
    }
}

/// Whether the request carries a bearer token, valid or not. Such a request is decided by the token
/// alone, never by a cookie.
pub fn presents_bearer(request: &Request) -> bool {
    request
        .header(header::AUTHORIZATION)
        .and_then(|value| value.get(..6))
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("bearer"))
}
