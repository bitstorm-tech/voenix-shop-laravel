use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::File;
use laravel::http::middleware::{CacheHeaders, LimitUploads, Throttle, Timeout};
use laravel::prelude::*;
use laravel::routing::{Action, resource};

use crate::http::handlers::admin::{
    access_tokens, article_categories, article_category_positions, article_subcategories,
    article_subcategory_example_images, article_subcategory_positions, background_removals, countries,
    magic_coin_grants, magic_coin_request_approvals, magic_coin_request_blocks, magic_coin_request_rejections,
    magic_coin_requests, mug_positions, mug_variant_example_images, mugs, operations, order_payment_rechecks,
    order_production_pdfs, order_statuses, orphan_images, price_calculations, print_images as admin_print_images,
    production_destinations, promotions, prompt_categories, prompt_category_positions, prompt_example_images,
    prompt_positions, prompt_slot_variants, prompt_slots, prompt_subcategories, prompt_subcategory_positions, prompts,
    spod_article_positions, spod_articles, spod_catalog_syncs, spod_job_releases, spod_simulations,
    spod_webhook_subscriptions, supplier_logins, suppliers, vat,
};
use crate::http::handlers::{
    cart_items, cart_order_items, cart_promotions, carts, checkouts, editor, email_changes, email_confirmations,
    generated_images, home, magic_coin_request, new_passwords, order_confirmations, order_invoices, order_links,
    order_payments, orders, password_reset_links, passwords, print_images, privacy, production_job_documents,
    production_job_shipments, production_jobs, products, profile, registration, session, shipping, wizard,
};
use crate::http::middleware::{
    admin_session, authenticate_admin, no_referrer, require_verified_customer, supplier_pages, throttle_all_generations,
};

/// A generation waits up to 2 × 120 s for fal.ai, and a SPOD call up to its destination's timeout.
/// Past the framework's 30 s the client got a 503 while the work, and the coin, went on. Scanning
/// tens of thousands of images or laying out a PDF of large print images comes close to 30 s too.
pub(crate) fn slow() -> Timeout {
    Timeout::after(255.seconds())
}

/// The source's limit: an image over 10 MiB but within it is a field error, not a `413`.
fn image_upload() -> LimitUploads {
    LimitUploads::bytes(30_000_000)
}

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/products", products::index);
    route.get("/wizard", wizard::show);
    route.get("/editor", editor::show);
    route.get("/editor/{draft}", editor::show);
    route.inertia("/about", "Shop/About");
    route.inertia("/faq", "Shop/Faq");
    route.inertia("/terms", "Shop/Terms");
    route.inertia("/returns", "Shop/Returns");
    route.inertia("/payment", "Shop/Payment");
    route.inertia("/imprint", "Shop/Imprint");
    route.get("/shipping", shipping::show);
    route.get("/privacy", privacy::show);
    route.get("/order/{token}", order_links::show).middleware(no_referrer);
    // The browser must see the replacement for the old shop's worker on its next update check...
    route
        .get("/sw.js", async || File::new("public/sw.js"))
        .middleware(CacheHeaders::new().no_cache());

    route.middleware(require_verified_customer).group(|route| {
        route.delete("/cart", carts::destroy);
        route.post("/cart/items", cart_items::store).middleware(image_upload());
        route.patch("/cart/items/{cart_item}", cart_items::update);
        route.delete("/cart/items/{cart_item}", cart_items::destroy);
        route
            .post("/cart/promotion", cart_promotions::store)
            .middleware(Throttle::per(20, 15.minutes()).bucket("cart-promotion"));
        route.delete("/cart/promotion", cart_promotions::destroy);
        route.post("/cart/order-items/{id}", cart_order_items::store);
        route.get("/print-images/{size}/{id}", print_images::show);
        route
            .post("/checkout", checkouts::store)
            .middleware(Throttle::per(20, 15.minutes()).bucket("checkout"));
        route
            .post("/orders/{id}/payment", order_payments::store)
            .middleware(Throttle::per(20, 15.minutes()).bucket("order-payment"));

        // A cart, a checkout and an order name what a customer buys and, from the checkout on, where
        // they live; no cache may keep them.
        route.middleware(CacheHeaders::new().no_store()).group(|route| {
            route.get("/cart", carts::show);
            route.get("/checkout", checkouts::create);
            route.get("/order-confirmation", order_confirmations::show);
            route.get("/orders", orders::index);
            route.get("/orders/{id}/invoice", order_invoices::show);
        });

        route
            .post("/generated-images", generated_images::store)
            .middleware(image_upload())
            .middleware(Throttle::per_hour(20).bucket("generated-images"))
            .middleware(throttle_all_generations)
            .middleware(slow());
    });

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route
            .post("/login", session::store)
            .middleware(Throttle::per(20, 15.minutes()).bucket("login"));
        route.get("/register", registration::create);
        route
            .post("/register", registration::store)
            .middleware(Throttle::per_hour(5).bucket("register"));
        route.get("/forgot-password", password_reset_links::create);
        route
            .post("/forgot-password", password_reset_links::store)
            .middleware(Throttle::per_hour(5).bucket("forgot-password"));
        route
            .get("/reset-password/{token}", new_passwords::create)
            .middleware(no_referrer);
        route.post("/reset-password", new_passwords::store);
    });

    route
        .get("/confirm-change-email/{user}", email_changes::show)
        .middleware(no_referrer);
    route.put("/confirm-change-email/{user}", email_changes::update);

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", session::destroy);
        route.get("/verify-email", email_confirmations::show);
        route
            .post("/verify-email", email_confirmations::store)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", email_confirmations::update)
            .middleware(no_referrer)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
    });

    route
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .group(|route| {
            route.get("/profile", profile::edit);
            route.put("/profile", profile::update);
            route.post("/profile/email", email_changes::store);
            route.put("/profile/password", passwords::update);
            route.get("/magic-coin-request", magic_coin_request::show);
            route
                .post("/magic-coin-request", magic_coin_request::store)
                .middleware(Throttle::per_hour(10).bucket("magic-coin-request"));
        });

    // A job names a customer and an address; no cache may keep it.
    route
        .middleware(Authenticate)
        .middleware(CacheHeaders::new().no_store())
        .group(|route| {
            route
                .get("/supplier/production-jobs", production_jobs::index)
                .middleware(supplier_pages);
            route.get(
                "/production-jobs/{production_job}/document",
                production_job_documents::show,
            );
            route.post(
                "/production-jobs/{production_job}/shipment",
                production_job_shipments::store,
            );
        });

    route.redirect("/admin", "/admin/orders");
    route.redirect("/supplier", "/supplier/production-jobs");

    route.prefix("/admin").middleware(admin_session).group(|route| {
        // Orders, production, logins and credentials: a session only...
        route.post("/suppliers/{supplier}/logins", supplier_logins::store);
        route.delete("/supplier-logins/{user}", supplier_logins::destroy);
        // The index loads every SPOD destination's webhooks from the partner.
        resource!(production_destinations).middleware_for([Action::Index], slow());
        route.post(
            "/production-destinations/{production_destination}/spod-catalog-sync",
            spod_catalog_syncs::store,
        );
        route
            .post(
                "/production-destinations/{production_destination}/spod-webhook-subscription",
                spod_webhook_subscriptions::store,
            )
            .middleware(slow());
        route
            .get("/production-jobs", crate::http::handlers::admin::production_jobs::index)
            .middleware(CacheHeaders::new().no_store());
        route.post(
            "/production-jobs/{production_job}/spod-release",
            spod_job_releases::store,
        );
        route.get("/spod-simulations", spod_simulations::index);
        route
            .post("/spod-simulations", spod_simulations::store)
            .middleware(slow());
        // Requests carry customer e-mails, and a grant spends paid generation budget.
        route.middleware(CacheHeaders::new().no_store()).group(|route| {
            route.get("/magic-coin-requests", magic_coin_requests::index);
            route.post(
                "/magic-coin-requests/{magic_coin_request}/approval",
                magic_coin_request_approvals::store,
            );
            route.post(
                "/magic-coin-requests/{magic_coin_request}/rejection",
                magic_coin_request_rejections::store,
            );
            route.post("/magic-coin-grants", magic_coin_grants::store);
            route.delete(
                "/magic-coin-request-blocks/{magic_coin_request_block}",
                magic_coin_request_blocks::destroy,
            );
        });
        route
            .post("/background-removals", background_removals::store)
            .middleware(image_upload())
            .middleware(slow());
        // An order names a customer, an address and their payments; no cache may keep it.
        route.middleware(CacheHeaders::new().no_store()).group(|route| {
            route.get("/orders", crate::http::handlers::admin::orders::index);
            route.get("/orders/{order}", crate::http::handlers::admin::orders::show);
            route.post("/orders/{order}/payment-recheck", order_payment_rechecks::store);
            route.post("/orders/{order}/status", order_statuses::store);
            route
                .get(
                    "/orders/{order}/production-pdfs/{supplier}",
                    order_production_pdfs::show,
                )
                .middleware(slow());
            resource!(access_tokens);
        });
        route.get("/print-images/{size}/{filename}", admin_print_images::show);
    });

    // The catalog and master data, which an access token may administer too. A route opens here
    // only when it is no order or production route, answers no text a customer wrote, and creates
    // no login or credential.
    route.prefix("/admin").middleware(authenticate_admin).group(|route| {
        resource!(countries);
        resource!(suppliers);
        resource!(vat);
        route.post("/price-calculations", price_calculations::store);
        resource!(promotions);
        resource!(prompt_categories);
        route.put(
            "/prompt-categories/{prompt_category}/position",
            prompt_category_positions::update,
        );
        resource!(prompt_subcategories);
        route.put(
            "/prompt-subcategories/{prompt_subcategory}/position",
            prompt_subcategory_positions::update,
        );
        resource!(prompt_slots);
        resource!(prompt_slot_variants);
        resource!(prompts);
        route.put("/prompts/{prompt}/position", prompt_positions::update);
        route
            .post("/prompt-example-images", prompt_example_images::store)
            .middleware(image_upload());
        resource!(article_categories);
        route.put(
            "/article-categories/{article_category}/position",
            article_category_positions::update,
        );
        resource!(article_subcategories);
        route.put(
            "/article-subcategories/{article_subcategory}/position",
            article_subcategory_positions::update,
        );
        route
            .post(
                "/article-subcategory-example-images",
                article_subcategory_example_images::store,
            )
            .middleware(image_upload());
        resource!(mugs);
        route.put("/mugs/{mug}/position", mug_positions::update);
        route
            .post("/mug-variant-example-images", mug_variant_example_images::store)
            .middleware(image_upload());
        resource!(spod_articles);
        route.put("/spod-articles/{spod_article}/position", spod_article_positions::update);
        // Findings and orphaned images can name orders and print images.
        route.middleware(CacheHeaders::new().no_store()).group(|route| {
            route.get("/operations", operations::index);
            route.get("/orphan-images", orphan_images::index).middleware(slow());
            route
                .delete("/orphan-images", orphan_images::destroy)
                .middleware(slow());
        });
    });

    route.fallback(async || laravel::abort(404));
}
