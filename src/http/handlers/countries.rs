use laravel::prelude::*;
use serde::Serialize;

use crate::models::Country;
use crate::support::logging::error_details;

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
    Ok(Json(destinations().await?))
}

/// A failed lookup must leave the address form usable. An empty list means no routes are open.
pub async fn for_address_form() -> Option<Vec<Destination>> {
    match destinations().await {
        Ok(countries) => Some(countries),
        Err(error) => {
            tracing::warn!(error = error_details(&error), "Could not load shipping countries");
            None
        }
    }
}

pub async fn destinations() -> laravel::Result<Vec<Destination>> {
    let countries = Country::query().order_by(Country::code).get().await?;
    Ok(countries.into_iter().map(Destination::from).collect())
}
