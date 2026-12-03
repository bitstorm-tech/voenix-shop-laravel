use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{MagicCoinRequest, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let is_admin = user.as_ref().is_some_and(|user| user.is_admin);

        Ok(props! {
            // Lazy, so a page rendered after an approval already counts one request less...
            admin_menu_counts => inertia::lazy(async move || -> laravel::Result<Option<serde_json::Value>> {
                if !is_admin {
                    return Ok(None);
                }
                let pending = MagicCoinRequest::pending_count().await?;

                Ok(Some(json!({ "pending_magic_coin_requests": pending })))
            }),
            auth => json!({ "user": user.map(|user| json!({ "email": user.email })) }),
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
