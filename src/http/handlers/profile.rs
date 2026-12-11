use laravel::db::Json;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::countries::Destination;
use crate::models::{Country, PostalAddress, User};

#[laravel::input]
#[validate(authenticated, form = "addresses")]
pub struct Profile {
    pub shipping_address: Option<PostalAddress>,
    pub has_separate_billing_address: bool,
    pub billing_address: Option<PostalAddress>,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let countries: Vec<Destination> = Country::query()
        .order_by(Country::code)
        .get()
        .await?
        .into_iter()
        .map(Destination::from)
        .collect();

    head::merge(Head::new().title("Mein Profil"));

    Ok(inertia::render("Profile/Edit", props! { profile => user, countries }))
}

/// Replaces both addresses; without a separate billing address none is kept. The checkbox is kept
/// as ticked, even while its address is empty.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<Profile>,
) -> laravel::Result<Redirect> {
    let billing_address = form.billing_address.filter(|_| form.has_separate_billing_address);

    update!(user {
        shipping_address: stored(form.shipping_address),
        billing_address: stored(billing_address),
        has_separate_billing_address: form.has_separate_billing_address,
    })
    .await?;

    Ok(Redirect::back().with("status", "profile.addressesSaved"))
}

fn stored(address: Option<PostalAddress>) -> Option<Json<PostalAddress>> {
    address.filter(|address| !address.is_blank()).map(Json)
}
