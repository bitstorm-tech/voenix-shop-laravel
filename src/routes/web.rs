use laravel::auth::Authenticate;
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::admin::countries;
use crate::http::handlers::welcome;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.prefix("/admin").middleware(Authenticate).group(|route| {
        resource!(countries);
    });

    route.fallback(async || laravel::abort(404));
}
