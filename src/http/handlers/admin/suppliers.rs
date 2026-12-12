use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::guards;
use crate::models::{Country, Supplier, SupplierPolicy, User};
use crate::support::constraints;

#[laravel::input(fills = Supplier)]
#[validate(authorize(SupplierPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct SupplierInput {
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub title: Option<String>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub first_name: Option<String>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub last_name: Option<String>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub street: Option<String>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub house_number: Option<String>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub city: Option<String>,
    #[validate(max_length(20))]
    #[schemars(length(max = 20))]
    pub postal_code: Option<String>,
    #[validate(exists(Country::id), label = "country")]
    pub country_id: Option<i64>,
    #[validate(max_length(255), label = "phone 1")]
    #[schemars(length(max = 255))]
    pub phone_number1: Option<String>,
    #[validate(max_length(255), label = "phone 2")]
    #[schemars(length(max = 255))]
    pub phone_number2: Option<String>,
    #[validate(max_length(255), label = "phone 3")]
    #[schemars(length(max = 255))]
    pub phone_number3: Option<String>,
    #[validate(max_length(255), email)]
    #[schemars(length(max = 255))]
    pub email: Option<String>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub website: Option<String>,
}

pub async fn index(user: Authenticated<User>, request: Request) -> laravel::Result<Page> {
    user.authorize(SupplierPolicy::manage, ()).await?;

    let mut suppliers = Supplier::query().with(Supplier::country);
    if !guards::presents_bearer(&request) {
        suppliers =
            suppliers.with(Supplier::logins.query(|logins| logins.order_by(User::created_at).order_by(User::id)));
    }
    let suppliers = suppliers.order_by(Supplier::name).order_by(Supplier::id).get().await?;
    let countries = Country::query().order_by(Country::name).get().await?;

    head::merge(Head::new().title("Suppliers"));

    Ok(inertia::render(
        "Admin/Suppliers/Index",
        props! { suppliers, countries },
    ))
}

pub async fn store(Valid(input): Valid<SupplierInput>) -> laravel::Result<Redirect> {
    let supplier = create!(Supplier { ..input }).await?;

    inertia::flash("toast", format!("{} was created.", supplier.name))?;

    Ok(redirect!(index))
}

pub async fn update(mut supplier: Supplier, Valid(input): Valid<SupplierInput>) -> laravel::Result<Redirect> {
    update!(supplier { ..input }).await?;

    inertia::flash("toast", format!("{} was saved.", supplier.name))?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, supplier: Supplier) -> laravel::Result<Redirect> {
    user.authorize(SupplierPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", supplier.name);
    match supplier.delete().await {
        Err(error) if constraints::is_foreign_key_violation(&error) => {
            invalid!(supplier => "This supplier is still used by mugs, production destinations or supplier logins and cannot be deleted.")
        }
        result => result?,
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}
