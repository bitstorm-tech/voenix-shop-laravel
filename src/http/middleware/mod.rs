mod handle_inertia_requests;

use laravel::http::middleware::Throttle;
use laravel::http::{Method, Next, middleware};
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

/// The old WordPress shop's addresses that bots and bookmarks still ask for.
const LEGACY_REDIRECTS: [(&str, &str); 9] = [
    ("/impressum", "/imprint"),
    ("/widerruf", "/returns"),
    ("/versand", "/shipping"),
    ("/zahlung", "/payment"),
    ("/faq", "/faq"),
    ("/ueber-uns", "/about"),
    ("/tassenuebersicht", "/"),
    ("/firmenkunden", "/about"),
    ("/pdf/agbs.pdf", "/terms"),
];

/// Moves a legacy address permanently, matched without regard to case or a trailing slash and
/// keeping its query. Global, because the router would answer `/faq/` as `/faq` itself.
#[middleware]
pub async fn redirect_legacy_pages(request: Request, next: Next) -> Response {
    let path = request.path();
    let normalized = path.trim_end_matches('/').to_lowercase();
    let target = LEGACY_REDIRECTS
        .iter()
        .find(|(legacy, _)| *legacy == normalized)
        .map(|(_, target)| *target)
        .filter(|target| *target != path);

    match target {
        Some(target) if matches!(*request.method(), Method::GET | Method::HEAD) => {
            let to = match request.uri().query() {
                Some(query) => format!("{target}?{query}"),
                None => target.to_owned(),
            };
            Redirect::to(to).permanent().into_response()
        }
        _ => next.run(request).await,
    }
}
