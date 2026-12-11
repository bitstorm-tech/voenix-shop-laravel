use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::email_confirmations;
use crate::http::handlers::session::RedirectTarget;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Registration {
    #[transform(lowercase)]
    #[validate(
        required,
        email,
        max_length(255),
        unique(User::email).message("auth.register.errors.emailTaken")
    )]
    pub email: String,
    #[validate(required, password, confirmed.message("auth.register.errors.passwordMismatch"))]
    pub password: Password,
}

/// Passes `redirect` on to the login link.
pub async fn create(Query(target): Query<RedirectTarget>) -> Page {
    head::merge(Head::new().title("Registrieren"));

    inertia::render("Auth/Register", props! { redirect => target.redirect })
}

/// The new account is signed in right away but shops only once its address is confirmed.
pub async fn store(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<Registration>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;
    if !email_confirmations::send(&verification, &user).await? {
        return Ok(redirect!(email_confirmations::show).with("status", "auth.register.errors.mailDeliveryFailed"));
    }

    Ok(redirect!(email_confirmations::show))
}
