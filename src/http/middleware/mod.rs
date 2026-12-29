mod admin_dispatch;
mod handle_inertia_requests;

use laravel::auth::{Authenticate, MustVerifyEmail};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::http::{HeaderValue, Method, Next, header, middleware};
use laravel::lang;
use laravel::prelude::*;

use crate::config::services::Generator;
use crate::http::guards::{self, AccessTokens};
use crate::http::handlers::{email_confirmations, home};
use crate::models::User;

pub use admin_dispatch::{AdminDispatch, ProvideAdminDispatch, rejoin_mcp_context};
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

/// The frontend sends the language chosen in the shop as `Accept-Language`.
#[middleware]
pub async fn localize(request: Request, next: Next) -> Response {
    lang::set_locale(request.preferred_locale());

    next.run(request).await
}

/// Guests shop under their guest token, a signed-in customer only once the address is confirmed:
/// an account a stranger registered for someone else's address can neither order nor spend coins.
#[middleware]
pub async fn require_verified_customer(request: Request, next: Next) -> laravel::Result<Response> {
    let user: Option<User> = request.user().await?;
    if !user.is_some_and(|user| !user.has_verified_email()) {
        return Ok(next.run(request).await);
    }

    match request.expects_json() {
        true => Err(laravel::abort_with(403, "Your email address is not verified.")),
        false => Ok(redirect!(email_confirmations::show).into_response()),
    }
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

/// Webhook secrets and link tokens are path segments, so a log line names the route instead. The
/// JSON format replaces the request's `path` with it; the text format would only add a second one.
#[middleware]
pub async fn log_route_instead_of_path(request: Request, next: Next) -> Response {
    if let Some(route) = request.current_route() {
        tracing::Span::current().record("path", route.uri());
    }
    next.run(request).await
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
const WORDPRESS_REDIRECTS: [(&str, &str); 9] = [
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

/// The previous shop edited categories, suppliers and VAT in their lists.
fn shop_bookmark(path: &str) -> Option<String> {
    if path == "/supplier/jobs" {
        return Some("/supplier/production-jobs".to_owned());
    }

    let admin = path.strip_prefix("/admin/")?;
    let target = match admin {
        "coupons" => "promotions",
        "articles/mugs" => "mugs",
        "articles/mugs/new" => "mugs/create",
        "articles/spod" => "spod-articles",
        "articles/categories" => "article-categories",
        "prompts/categories" => "prompt-categories",
        "prompts/slots" => "prompt-slots",
        "prompts/new" => "prompts/create",
        "logistics" => "production-jobs",
        "logistics/destinations" => "production-destinations",
        "logistics/spod-simulation" => "spod-simulations",
        "magic-coins" => "magic-coin-requests",
        "images/orphans" => "orphan-images",
        _ => return shop_editor_bookmark(admin),
    };
    Some(format!("/admin/{target}"))
}

fn shop_editor_bookmark(admin: &str) -> Option<String> {
    if let Some(editor) = admin.strip_suffix("/edit") {
        let (collection, id) = editor.rsplit_once('/')?;
        let resource = match collection {
            "articles/mugs" => "mugs",
            "articles/spod" => "spod-articles",
            _ => return None,
        };
        let id = id.parse::<u64>().ok()?;
        return Some(format!("/admin/{resource}/{id}/edit"));
    }

    let (collection, key) = admin.rsplit_once('/')?;
    if key != "new" && key.parse::<u64>().is_err() {
        return None;
    }
    match collection {
        "articles/categories" => Some("/admin/article-categories".to_owned()),
        "suppliers" | "vat" => Some(format!("/admin/{collection}")),
        _ => None,
    }
}

/// Moves a legacy address permanently, matched without regard to case or a trailing slash and
/// keeping its query. Global, because the router would answer `/faq/` as `/faq` itself.
#[middleware]
pub async fn redirect_legacy_pages(request: Request, next: Next) -> Response {
    let path = request.path();
    let normalized = path.trim_end_matches('/').to_lowercase();
    let target = match *request.method() {
        Method::GET if normalized.starts_with("/admin/") || normalized.starts_with("/supplier/") => {
            shop_bookmark(&normalized)
        }
        Method::GET | Method::HEAD => WORDPRESS_REDIRECTS
            .iter()
            .find(|(legacy, _)| *legacy == normalized)
            .map(|(_, target)| target.to_string()),
        _ => None,
    };

    let Some(mut target) = target.filter(|target| target != path) else {
        return next.run(request).await;
    };
    if let Some(query) = request.uri().query() {
        target.push('?');
        target.push_str(query);
    }
    Redirect::to(target).permanent().into_response()
}

/// Drops the cookies of a request that presents a bearer token, so no session rides along and the
/// token alone decides who is asking.
#[middleware]
pub async fn forget_cookies_of_bearer_requests(request: Request, next: Next) -> Response {
    if !guards::presents_bearer(&request) {
        return next.run(request).await;
    }

    let mut request = request.into_http();
    request.headers_mut().remove(header::COOKIE);
    next.run(Request::from_http(request)).await
}

/// The framework's CSRF protection, except for a bearer request: it carries no cookie, so there is
/// no session a forged request could act in, and a browser never attaches a bearer token by itself.
#[middleware]
pub async fn prevent_request_forgery(request: Request, next: Next) -> laravel::Result<Response> {
    if guards::presents_bearer(&request) {
        return Ok(next.run(request).await);
    }

    PreventRequestForgery::new().handle(request, next).await
}

/// The admin routes that open for an access token: a bearer request is decided by its token, any
/// other by the session. The handlers' policies still require an admin either way.
#[middleware]
pub async fn authenticate_admin(request: Request, next: Next) -> laravel::Result<Response> {
    if guards::presents_bearer(&request) {
        return Authenticate::via::<AccessTokens>().handle(request, next).await;
    }
    if is_page_of_another_role(&request, |user| user.is_admin).await? {
        return Ok(redirect!(home::show).into_response());
    }

    Authenticate.handle(request, next).await
}

/// The admin routes for a session only. One layer with the authentication, because a sync run in a
/// test request already comes close to the stack's end.
#[middleware]
pub async fn admin_session(request: Request, next: Next) -> laravel::Result<Response> {
    if is_page_of_another_role(&request, |user| user.is_admin).await? {
        return Ok(redirect!(home::show).into_response());
    }

    Authenticate.handle(request, next).await
}

#[middleware]
pub async fn supplier_pages(request: Request, next: Next) -> laravel::Result<Response> {
    if is_page_of_another_role(&request, |user| user.supplier_id.is_some()).await? {
        return Ok(redirect!(home::show).into_response());
    }

    Ok(next.run(request).await)
}

/// A signed-in visitor who opens a page of a role they lack goes back to the shop, as in the
/// TypeScript shop; a form, a download or JSON still meets the handler's policy and its 403.
async fn is_page_of_another_role(request: &Request, has_role: fn(&User) -> bool) -> laravel::Result<bool> {
    if *request.method() != Method::GET || request.expects_json() {
        return Ok(false);
    }
    let user: Option<User> = request.user().await?;

    Ok(user.is_some_and(|user| !has_role(&user)))
}

/// The MCP transport's guard against DNS rebinding: a browser page of another origin may not talk
/// to the endpoint. AI clients send no `Origin`.
#[middleware]
pub async fn refuse_foreign_origins(request: Request, next: Next) -> laravel::Result<Response> {
    let app_url = &laravel::config().app.url;
    let is_foreign = request
        .header(header::ORIGIN)
        .is_some_and(|origin| origin != origin_of(app_url));
    if is_foreign {
        return Err(laravel::abort_with(403, "Origin not allowed."));
    }

    Ok(next.run(request).await)
}

fn origin_of(url: &str) -> &str {
    let host_start = url.find("://").map_or(0, |scheme_end| scheme_end + 3);
    let host_end = url[host_start..].find('/').map_or(url.len(), |end| host_start + end);

    &url[..host_end]
}
