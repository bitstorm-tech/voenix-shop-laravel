use laravel::inertia::{self, Page, props};

use crate::http::handlers::countries::Destination;
use crate::models::Country;

pub async fn show() -> laravel::Result<Page> {
    let countries: Vec<Destination> = Country::query()
        .order_by(Country::code)
        .get()
        .await?
        .into_iter()
        .map(Destination::from)
        .collect();

    Ok(inertia::render("Shop/Shipping", props! { countries }))
}
