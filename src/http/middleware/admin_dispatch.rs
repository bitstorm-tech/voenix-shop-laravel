use std::convert::Infallible;
use std::task::{Context, Poll};

use laravel::axum::body::Body;
use laravel::axum::extract::{OriginalUri, Request as HttpRequest};
use laravel::axum::http::Extensions;
use laravel::axum::response::Response as HttpResponse;
use laravel::axum::routing::Route;
use laravel::context::Context as AppContext;
use laravel::http::{Next, Request, Response, middleware};
use laravel_core::context::Internals;
use tower::{Layer, Service, ServiceExt};

use crate::support::mcp;

/// The application's routes, handed to the MCP endpoint so its tools can call an admin route
/// in-process, through every middleware a request from outside passes. The framework offers no such
/// call, so a global layer captures the routes behind it.
// shortcut: a sub-request runs in the MCP request's framework context (its `once` values and
// published form input), which no admin route relies on today; switch to the framework's own
// in-process request once laravel-rust offers one.
#[derive(Clone)]
pub struct AdminDispatch {
    routes: Route,
    /// What the framework put on the MCP request before its middleware ran: the services, the
    /// configuration, the encrypter...
    extensions: Extensions,
}

impl AdminDispatch {
    pub async fn send(&self, mut request: HttpRequest) -> HttpResponse {
        *request.extensions_mut() = self.extensions.clone();
        // The copied `OriginalUri` names the MCP endpoint, and the framework reads the path and query from it.
        let uri = OriginalUri(request.uri().clone());
        request.extensions_mut().insert(uri);
        // The cache is shared with the MCP request; a fresh one keeps its user away from a route
        // that has to find its own...
        request
            .extensions_mut()
            .insert(laravel_http::auth::AuthCache::default());

        // The context keeps the first route it sees, the MCP endpoint's. In one without a request the
        // router leaves the admin route on the request itself, until `rejoin_mcp_context`...
        let context = AppContext::current().expect("the MCP request runs in the application's context");
        let routing = context.fresh();
        request.extensions_mut().insert(McpContext(context));

        routing
            .scope(self.routes.clone().oneshot(request))
            .await
            .unwrap_or_else(|never| match never {})
    }
}

#[derive(Clone)]
struct McpContext(AppContext);

/// Brings a request of [`AdminDispatch`] back into the MCP request's context, which sessions and
/// flashed messages need. Runs first in the `web` group; any other request passes untouched.
#[middleware]
pub async fn rejoin_mcp_context(request: Request, next: Next) -> Response {
    match request.extension::<McpContext>().cloned() {
        Some(McpContext(context)) => context.scope(next.run(request)).await,
        None => next.run(request).await,
    }
}

/// Puts an [`AdminDispatch`] on requests to the MCP endpoint. Registered first among the global
/// middleware, so the routes it captures include every other one.
#[derive(Clone, Copy, Debug)]
pub struct ProvideAdminDispatch;

impl Layer<Route> for ProvideAdminDispatch {
    type Service = WithAdminDispatch;

    fn layer(&self, routes: Route) -> WithAdminDispatch {
        WithAdminDispatch(routes)
    }
}

#[derive(Clone)]
pub struct WithAdminDispatch(Route);

impl Service<HttpRequest> for WithAdminDispatch {
    type Response = HttpResponse;
    type Error = Infallible;
    type Future = <Route as Service<HttpRequest>>::Future;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Service::<HttpRequest>::poll_ready(&mut self.0, cx)
    }

    fn call(&mut self, mut request: HttpRequest<Body>) -> Self::Future {
        if request.uri().path() == mcp::PATH {
            let dispatch = AdminDispatch {
                routes: self.0.clone(),
                extensions: request.extensions().clone(),
            };
            request.extensions_mut().insert(dispatch);
        }

        self.0.call(request)
    }
}
