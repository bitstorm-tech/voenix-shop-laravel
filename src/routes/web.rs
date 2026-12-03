use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::admin::{
    article_categories, article_category_positions, article_subcategories, article_subcategory_example_images,
    article_subcategory_positions, countries, mug_positions, mug_variant_example_images, mugs, price_calculations,
    production_destinations, promotions, prompt_categories, prompt_category_positions, prompt_example_images,
    prompt_positions, prompt_slot_variants, prompt_slots, prompt_subcategories, prompt_subcategory_positions, prompts,
    spod_article_positions, spod_articles, spod_catalog_syncs, suppliers, vat,
};
use crate::http::handlers::{registration, session, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route.post("/login", session::store);
        route.get("/register", registration::create);
        route
            .post("/register", registration::store)
            .middleware(Throttle::per_minute(10).bucket("register"));
    });
    route.post("/logout", session::destroy).middleware(Authenticate);

    route.prefix("/admin").middleware(Authenticate).group(|route| {
        resource!(countries);
        resource!(suppliers);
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
