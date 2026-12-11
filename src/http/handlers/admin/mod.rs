use laravel::prelude::*;

pub mod access_tokens;
pub mod article_categories;
pub mod article_category_positions;
pub mod article_subcategories;
pub mod article_subcategory_example_images;
pub mod article_subcategory_positions;
pub mod background_removals;
pub mod countries;
pub mod magic_coin_grants;
pub mod magic_coin_request_approvals;
pub mod magic_coin_request_blocks;
pub mod magic_coin_request_rejections;
pub mod magic_coin_requests;
pub mod mug_positions;
pub mod mug_variant_example_images;
pub mod mugs;
pub mod operations;
pub mod order_payment_rechecks;
pub mod order_production_pdfs;
pub mod order_statuses;
pub mod orders;
pub mod orphan_images;
pub mod price_calculations;
pub mod print_images;
pub mod production_destinations;
pub mod production_jobs;
pub mod promotions;
pub mod prompt_categories;
pub mod prompt_category_positions;
pub mod prompt_example_images;
pub mod prompt_positions;
pub mod prompt_slot_variants;
pub mod prompt_slots;
pub mod prompt_subcategories;
pub mod prompt_subcategory_positions;
pub mod prompts;
pub mod spod_article_positions;
pub mod spod_articles;
pub mod spod_catalog_syncs;
pub mod spod_job_releases;
pub mod spod_simulations;
pub mod spod_webhook_subscriptions;
pub mod supplier_logins;
pub mod suppliers;
pub mod vat;

/// The list `index` points at, with the filters the editor was opened with: the editor sends them
/// along in the query string of its save and delete requests.
fn filtered_list(index: String, request: &Request) -> Redirect {
    match request.uri().query() {
        Some(query) => Redirect::to(format!("{index}?{query}")),
        None => Redirect::to(index),
    }
}
