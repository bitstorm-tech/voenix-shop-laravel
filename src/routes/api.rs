use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{countries, payment_webhooks, spod_webhooks};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/countries", countries::index);
    route.post("/payments/webhook/{secret}", payment_webhooks::store);
    route.post("/production/webhooks/spod/{secret}", spod_webhooks::store);
}
