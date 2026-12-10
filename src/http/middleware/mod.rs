mod handle_inertia_requests;

use laravel::http::middleware::Throttle;
use laravel::http::{HeaderValue, Method, Next, header, middleware};
use laravel::prelude::*;

use crate::config::services::Generator;

pub use handle_inertia_requests::HandleInertiaRequests;

const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; base-uri 'self'; object-src 'none'; \
    frame-ancestors 'none'; form-action 'self'; script-src 'self' 'unsafe-inline'; \
    style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; \
    connect-src 'self' data: blob:; worker-src 'self' blob:; manifest-src 'self'";

/// The browser-side protections of every response. A header a route already set, such as the
/// `no-referrer` of a page whose URL carries a token, is kept.
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let is_secure = request.is_secure();
    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    headers
        .entry(header::X_FRAME_OPTIONS)
        .or_insert(HeaderValue::from_static("DENY"));
    headers
        .entry(header::REFERRER_POLICY)
        .or_insert(HeaderValue::from_static("strict-origin-when-cross-origin"));
    // Vite's dev server serves the scripts from another origin...
    if !laravel::config().app.env.is_local() {
        let policy = match is_secure {
            true => format!("{CONTENT_SECURITY_POLICY}; upgrade-insecure-requests"),
            false => CONTENT_SECURITY_POLICY.to_owned(),
        };
        headers
            .entry(header::CONTENT_SECURITY_POLICY)
            .or_insert(HeaderValue::from_str(&policy).expect("the policy is ASCII"));
    }
    if is_secure {
        headers
            .entry(header::STRICT_TRANSPORT_SECURITY)
            .or_insert(HeaderValue::from_static("max-age=31536000; includeSubDomains"));
    }

    response
}

/// Vite names every file under `/build/assets/` after its content, so a browser may keep it for good.
#[middleware]
pub async fn cache_build_assets(request: Request, next: Next) -> Response {
    let is_build_asset = request.path().starts_with("/build/assets/");
    let response = next.run(request).await;

    match is_build_asset && response.status() == StatusCode::OK {
        true => response.with_header("cache-control", "public, max-age=31536000, immutable"),
        false => response,
    }
}

/// For a page whose URL carries a token, so no link on it hands the token to another site.
#[middleware]
pub async fn no_referrer(request: Request, next: Next) -> Response {
    next.run(request).await.with_header("referrer-policy", "no-referrer")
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
