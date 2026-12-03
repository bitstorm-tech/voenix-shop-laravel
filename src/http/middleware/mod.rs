mod handle_inertia_requests;

use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::config::services::Generator;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

/// Every generation costs fal.ai money, so all visitors together are capped as well.
#[middleware]
pub async fn throttle_all_generations(request: Request, next: Next) -> laravel::Result<Response> {
    let per_hour = laravel::config().section::<Generator>().global_max_per_hour;

    Throttle::per_hour(per_hour)
        .bucket("generated-images-global")
        .global()
        .handle(request, next)
        .await
}
