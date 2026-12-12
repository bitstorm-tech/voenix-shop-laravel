use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Country, CountryPolicy, User};

#[laravel::input(fills = Country)]
#[validate(authorize(CountryPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct CountryInput {
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
    #[transform(uppercase)]
    #[validate(required, regex(r"\A[A-Z]{2}\z").message("The :attribute field must be two letters."))]
    #[schemars(extend("pattern" = "^[A-Za-z]{2}$"))]
    pub code: String,
    #[validate(
        required,
        min_value(0).message("The :attribute must not be negative."),
        label = "shipping cost"
    )]
    #[schemars(range(min = 0))]
    pub shipping_cost_cents: i32,
    #[validate(
        min_value(1).message("The :attribute must be greater than zero."),
        label = "free shipping threshold"
    )]
    #[schemars(range(min = 1))]
    pub free_shipping_threshold_cents: Option<i32>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(CountryPolicy::manage, ()).await?;

    let countries = Country::query().order_by(Country::code).get().await?;

    head::merge(Head::new().title("Countries"));

    Ok(inertia::render("Admin/Countries/Index", props! { countries }))
}

pub async fn store(Valid(input): Valid<CountryInput>) -> laravel::Result<Redirect> {
    let country = or_taken(create!(Country { ..input }).await)?;

    inertia::flash("toast", format!("{} ({}) was created.", country.name, country.code))?;

    Ok(redirect!(index))
}

pub async fn update(mut country: Country, Valid(input): Valid<CountryInput>) -> laravel::Result<Redirect> {
    or_taken(update!(country { ..input }).await)?;

    inertia::flash("toast", format!("{} ({}) was saved.", country.name, country.code))?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, country: Country) -> laravel::Result<Redirect> {
    user.authorize(CountryPolicy::manage, ()).await?;

    let toast = format!("{} ({}) was deleted.", country.name, country.code);
    country.delete().await?;
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}

// The unique indexes decide what is taken, so a case variant or a concurrent write can't slip past a check...
fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "The country name or code is already taken.")
        }
        result => result,
    }
}
