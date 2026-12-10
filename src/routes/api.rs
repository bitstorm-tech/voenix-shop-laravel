use laravel::prelude::*;

use crate::http::handlers::{countries, payment_webhooks, readiness, spod_webhooks};

pub fn routes(route: &mut Router) {
    route.get("/ready", readiness::show);
    route.get("/countries", countries::index);
    route.post("/payments/webhook/{secret}", payment_webhooks::store);
    route.post("/production/webhooks/spod/{secret}", spod_webhooks::store);
}
