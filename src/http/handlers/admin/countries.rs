use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Country, CountryPolicy, User};

#[laravel::input(fills = Country)]
#[validate(authorize(CountryPolicy::manage))]
pub struct CountryInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(uppercase)]
    #[validate(required, regex(r"\A[A-Z]{2}\z").message("The :attribute field must be two letters."))]
    pub code: String,
    #[validate(required, min_value(0))]
    pub shipping_cost_cents: i32,
    #[validate(min_value(1))]
    pub free_shipping_threshold_cents: Option<i32>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Json<Vec<Country>>> {
    user.authorize(CountryPolicy::manage, ()).await?;

    Ok(Json(Country::query().order_by(Country::code).get().await?))
}

pub async fn store(Valid(input): Valid<CountryInput>) -> laravel::Result<Response> {
    let country = or_conflict(create!(Country { ..input }).await)?;

    let location = route!(show, &country)?;

    Ok(Created(country).with_header("location", location))
}

pub async fn show(user: Authenticated<User>, country: Country) -> laravel::Result<Json<Country>> {
    user.authorize(CountryPolicy::manage, ()).await?;

    Ok(Json(country))
}

pub async fn update(mut country: Country, Valid(input): Valid<CountryInput>) -> laravel::Result<Json<Country>> {
    or_conflict(update!(country { ..input }).await)?;

    Ok(Json(country))
}

pub async fn destroy(user: Authenticated<User>, country: Country) -> laravel::Result<NoContent> {
    user.authorize(CountryPolicy::manage, ()).await?;

    country.delete().await?;

    Ok(NoContent)
}

// The unique indexes decide what is taken, so a case variant or a concurrent write can't slip past a check...
fn or_conflict<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            laravel::abort!(409, "The country name or code is already taken.")
        }
        result => result,
    }
}
