use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{MagicCoinRequest, OperationsFinding, User};
use crate::support::guest::GuestToken;
use crate::support::{cart, production, storefront};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let is_admin = user.as_ref().is_some_and(|user| user.is_admin);
        let cart_owner = GuestToken::of(request).cart_owner(user.as_ref().map(|user| user.id));

        Ok(props! {
            // Lazy, so a page rendered after an approval already counts one request less...
            admin_menu_counts => inertia::lazy(async move || -> laravel::Result<Option<serde_json::Value>> {
                if !is_admin {
                    return Ok(None);
                }
                Ok(Some(json!({
                    "unshipped_orders": production::shipping::unshipped_order_count().await?,
                    "open_findings": OperationsFinding::open_count().await?,
                    "pending_magic_coin_requests": MagicCoinRequest::pending_count().await?,
                })))
            }),
            auth => json!({ "user": user.map(|user| json!({
                "email": user.email,
                "first_name": user.shipping_address.as_ref().and_then(|address| address.first_name.clone()),
                "is_admin": user.is_admin,
                "is_supplier": user.supplier_id.is_some(),
            })) }),
            // Lazy, so the page after an add already counts the new line...
            cart_items_count => inertia::lazy(async move || cart::item_count(&cart_owner).await),
            navigation => inertia::lazy(async || {
                let articles = storefront::articles().await?;
                storefront::navigation(&articles).await
            }),
            name => laravel::config().app.name.clone(),
            notice => request.session().ok().and_then(|session| session.get::<String>("notice")),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
