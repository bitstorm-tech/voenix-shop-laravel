use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::http::handlers::admin::countries;
use crate::http::handlers::home;
use crate::http::handlers::production_jobs;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Credentials {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required)]
    pub password: Password,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    head::merge(Head::new().title("Anmelden"));

    inertia::render("Auth/Login", ())
}

/// Wrong passwords lock the account for a while, whichever address they come from; the error
/// messages are the frontend's translation keys.
pub async fn store(auth: Auth<User>, Valid(credentials): Valid<Credentials>) -> laravel::Result<Redirect> {
    let lockout = Limit::per(15, 10.minutes());
    let key = format!("login:{}", credentials.email);

    if rate_limit::check(&key, lockout).await?.is_err() {
        invalid!(email => "auth.login.errors.lockedOut");
    }

    let Some(user) = auth.validate(&credentials.email, &credentials.password).await? else {
        rate_limit::hit(&key, lockout).await?;
        invalid!(email => "auth.login.errors.invalid");
    };

    if !user.has_verified_email() {
        invalid!(email => "auth.login.errors.emailNotConfirmed");
    }

    rate_limit::clear(&key).await?;
    auth.login(&user).await?;

    Ok(if user.is_admin {
        Redirect::intended(countries::index, ())
    } else if user.supplier_id.is_some() {
        Redirect::intended(production_jobs::index, ())
    } else {
        Redirect::intended(home::show, ())
    })
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(redirect!(create))
}
