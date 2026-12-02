use laravel::prelude::*;
use serde::Serialize;

use crate::models::Country;

/// A country as the storefront sees it: no id, and the dial code its address form needs.
#[derive(Serialize)]
pub struct Destination {
    name: String,
    code: String,
    dial_code: Option<String>,
    shipping_cost_cents: i32,
    free_shipping_threshold_cents: Option<i32>,
}

impl From<Country> for Destination {
    fn from(country: Country) -> Self {
        Self {
            dial_code: country.dial_code(),
            name: country.name,
            code: country.code,
            shipping_cost_cents: country.shipping_cost_cents,
            free_shipping_threshold_cents: country.free_shipping_threshold_cents,
        }
    }
}

pub async fn index() -> laravel::Result<Json<Vec<Destination>>> {
    let countries = Country::query().order_by(Country::code).get().await?;

    Ok(Json(countries.into_iter().map(Destination::from).collect()))
}
