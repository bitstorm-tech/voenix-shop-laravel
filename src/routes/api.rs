use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::guards::AccessTokens;
use crate::http::handlers::{countries, health, images, mcp, payment_webhooks, readiness, spod_webhooks};
use crate::http::middleware::refuse_foreign_origins;
use crate::routes::web::slow;

pub fn routes(route: &mut Router) {
    route.get("/health", health::show);
    route.get("/ready", readiness::show);
    route.get("/countries", countries::index);
    // Without a session, so a publicly cacheable answer never carries a cookie...
    route.get("/images/{size}/{*path}", images::show);
    route.post("/payments/webhook/{secret}", payment_webhooks::store);
    route.post("/production/webhooks/spod/{secret}", spod_webhooks::store);
    // A token only: the tools forward nothing but the Authorization header, so a session couldn't use them...
    route
        .post("/mcp", mcp::store)
        .middleware(slow())
        .middleware(refuse_foreign_origins)
        .middleware(Authenticate::via::<AccessTokens>());
}
