use laravel::auth::Auth;
use laravel::db::Json as DbJson;
use laravel::head::{self, Head};
use laravel::inertia::{self, Inertia, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::http::handlers::countries::Destination;
use crate::http::handlers::{carts, order_confirmations};
use crate::models::{Country, PostalAddress, User};
use crate::support::cart;
use crate::support::checkout::{self, CheckoutAddress, CheckoutInput, Outcome};
use crate::support::guest::GuestToken;
use crate::support::logging::error_details;

/// The checkout form for the visitor's cart; a signed-in customer finds it filled from the profile.
pub async fn create(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let user: Option<User> = request.user().await?;
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let cart = cart::view(&owner).await?;
    if cart.items.is_empty() {
        return Ok(redirect!(carts::show).into_response());
    }
    let countries: Vec<Destination> = Country::query()
        .order_by(Country::code)
        .get()
        .await?
        .into_iter()
        .map(Destination::from)
        .collect();
    let profile = user.map(|user| {
        json!({
            "email": user.email,
            "shipping_address": user.shipping_address.map(|address| address.0),
            "billing_address": user.billing_address.map(|address| address.0),
        })
    });

    head::merge(Head::new().title("Kasse"));

    Ok(inertia::render("Shop/Checkout", props! { cart, countries, profile }).into_response())
}

/// Places the order and sends the customer to Mollie, or straight to the confirmation when there is
/// nothing to pay. The addresses the customer chose to remember go to the profile once the order
/// stands.
pub async fn store(
    auth: Auth<User>,
    inertia: Inertia,
    input: ValidRequest<CheckoutInput>,
) -> laravel::Result<Response> {
    let (input, request) = input.into_parts();
    let user: Option<User> = request.user().await?;
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);

    let outcome = checkout::checkout(&owner, &input).await?;
    if let Some(user) = user
        && let Err(error) = remember_addresses(user, &input).await
    {
        tracing::warn!(
            error = error_details(&error),
            "Order placed but checkout addresses could not be saved to the profile"
        );
        inertia.flash("remember_address_failed", true);
    }

    Ok(match outcome {
        Outcome::Pay(url) => inertia.location(&url).into_response(),
        Outcome::Settled(order_id) => order_confirmations::redirect_to(order_id).into_response(),
    })
}

async fn remember_addresses(mut user: User, input: &CheckoutInput) -> laravel::Result<()> {
    let billing = input
        .billing_address
        .as_ref()
        .filter(|_| input.remember_billing_address);
    if !input.remember_shipping_address && billing.is_none() {
        return Ok(());
    }
    let shipping_address = match input.remember_shipping_address {
        true => Some(DbJson(postal(&input.shipping_address))),
        false => user.shipping_address.clone(),
    };
    let has_separate_billing_address = billing.is_some() || user.has_separate_billing_address;
    let billing_address = match billing {
        Some(address) => Some(DbJson(postal(address))),
        None => user.billing_address.clone(),
    };
    update!(user {
        shipping_address,
        billing_address,
        has_separate_billing_address
    })
    .await?;

    Ok(())
}

fn postal(address: &CheckoutAddress) -> PostalAddress {
    PostalAddress {
        first_name: Some(address.first_name.clone()),
        last_name: Some(address.last_name.clone()),
        street: Some(address.street.clone()),
        house_number: Some(address.house_number.clone()),
        postal_code: Some(address.postal_code.clone()),
        city: Some(address.city.clone()),
        country: Some(address.country.clone()),
        phone: address.phone.clone(),
    }
}
