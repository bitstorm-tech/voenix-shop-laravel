use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::admin::{
    article_categories, article_category_positions, article_subcategories, article_subcategory_example_images,
    article_subcategory_positions, countries, mug_positions, mug_variant_example_images, mugs, price_calculations,
    production_destinations, promotions, prompt_categories, prompt_category_positions, prompt_example_images,
    prompt_positions, prompt_slot_variants, prompt_slots, prompt_subcategories, prompt_subcategory_positions, prompts,
    spod_article_positions, spod_articles, spod_catalog_syncs, supplier_logins, suppliers, vat,
};
use crate::http::handlers::{
    email_changes, email_confirmations, new_passwords, password_reset_links, passwords, profile, registration, session,
    welcome,
};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route
            .post("/login", session::store)
            .middleware(Throttle::per(20, 15.minutes()).bucket("login"));
        route.get("/register", registration::create);
        route
            .post("/register", registration::store)
            .middleware(Throttle::per_hour(5).bucket("register"));
        route
            .post("/email-confirmations", email_confirmations::store)
            .middleware(Throttle::per_hour(5).bucket("email-confirmations"));
        route.get("/forgot-password", password_reset_links::create);
        route
            .post("/forgot-password", password_reset_links::store)
            .middleware(Throttle::per_hour(5).bucket("forgot-password"));
        route.get("/reset-password/{token}", new_passwords::create);
        route.post("/reset-password", new_passwords::store);
    });

    route.get("/confirm-email/{user}", email_confirmations::show);
    route.get("/confirm-change-email/{user}", email_changes::show);

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", session::destroy);
        route.get("/profile", profile::edit);
        route.put("/profile", profile::update);
        route.post("/profile/email", email_changes::store);
        route.put("/profile/password", passwords::update);
    });

    route.prefix("/admin").middleware(Authenticate).group(|route| {
        resource!(countries);
        resource!(suppliers);
        route.post("/suppliers/{supplier}/logins", supplier_logins::store);
        route.delete("/supplier-logins/{user}", supplier_logins::destroy);
        resource!(vat);
        route.post("/price-calculations", price_calculations::store);
        resource!(promotions);
        resource!(production_destinations);
        route.post(
            "/production-destinations/{production_destination}/spod-catalog-sync",
            spod_catalog_syncs::store,
        );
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
        route.post("/prompt-example-images", prompt_example_images::store);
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
        route.post(
            "/article-subcategory-example-images",
            article_subcategory_example_images::store,
        );
        resource!(mugs);
        route.put("/mugs/{mug}/position", mug_positions::update);
        route.post("/mug-variant-example-images", mug_variant_example_images::store);
        resource!(spod_articles);
        route.put("/spod-articles/{spod_article}/position", spod_article_positions::update);
    });

    route.fallback(async || laravel::abort(404));
}
