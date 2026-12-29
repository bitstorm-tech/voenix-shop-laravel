use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, Icon, ImageType, OgType};
use laravel::http::layer;
use laravel::http::middleware::{PreventRequestForgery, TokenMismatch, TrimStrings};
use laravel::prelude::*;
use laravel::{inertia, lang, model};
use tower_http::compression::CompressionLayer;

use crate::config::services::{self, Sweego};
use crate::http::middleware::{
    HandleInertiaRequests, ProvideAdminDispatch, cache_build_assets, forget_cookies_of_bearer_requests, localize,
    log_route_instead_of_path, prevent_request_forgery, redirect_legacy_pages, rejoin_mcp_context, security_headers,
};
use crate::models::User;
use crate::routes;
use crate::support::sweego::SweegoTransport;

const DESCRIPTION: &str =
    "Dein Foto, von KI neu interpretiert und auf Tassen und T-Shirts gedruckt. Personalisierte Geschenke von Voenix.";

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, _| {
            config.mail.add_mailer("sweego", MailerConfig::custom("sweego"));
        })
        .with_services(|app| {
            app.mail().extend("sweego", async |app, _mailer| {
                let api_key = app.config().section::<Sweego>().api_key.clone().unwrap_or_default();

                Ok(SweegoTransport { api_key })
            });
        })
        .with_head(|head, _| {
            head.defaults(
                Head::new()
                    .description(DESCRIPTION)
                    .og_type(OgType::Website)
                    .og_site_name("Voenix")
                    .og_title("Voenix Shop")
                    .og_locale("de_DE")
                    .icon(Icon::new("/favicon.svg").mime(ImageType::Svg))
                    .apple_touch_icon(Icon::new("/favicon.svg"))
                    .theme_color("#ffffff"),
            );
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_errors(|errors, _| {
            // An expired form goes back with a notice; anything but an Inertia visit keeps its 403...
            errors.render(|_: &TokenMismatch, request, _| {
                request.header("X-Inertia").map(|_| {
                    Redirect::back()
                        .status(303)
                        .with("notice", lang::get!("The page expired. Please try again."))
                })
            });
        })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).api(routes::api::routes).health("/up");
        })
        .booted(async |app| {
            let config = app.config();
            if !config.app.env.is_production() {
                return Ok(());
            }

            let problems = services::startup_problems(config).await;
            if !problems.is_empty() {
                return Err(laravel::Error::msg(format!(
                    "the configuration is invalid:\n  - {}",
                    problems.join("\n  - ")
                )));
            }
            services::log_startup(config).await;

            Ok(())
        })
        .with_middleware(|middleware, _| {
            middleware
                .prepend(layer(ProvideAdminDispatch))
                .append(localize)
                .append(security_headers)
                .append(cache_build_assets)
                .append(redirect_legacy_pages)
                .append(layer(CompressionLayer::new()));
            // A bearer request is decided by its access token alone: no cookie, and so no CSRF check...
            middleware.api(|api| {
                api.prepend(log_route_instead_of_path);
            });
            middleware.web(|web| {
                web.prepend(forget_cookies_of_bearer_requests)
                    .prepend(log_route_instead_of_path)
                    .prepend(rejoin_mcp_context)
                    .remove::<PreventRequestForgery>()
                    .append(prevent_request_forgery)
                    .append(inertia::middleware(HandleInertiaRequests));
            });
            // Spaces at either end may be part of a production destination's password or access token...
            middleware.replace(TrimStrings::except(["secret"]));
            // Sliplane's proxy terminates TLS and is the only way into the container...
            middleware.trust_proxies(["*"]);
        })
}

pub fn create() -> Application {
    configure().create()
}
