use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::email_confirmations;
use crate::http::handlers::session::RedirectTarget;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Registration {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, password, confirmed.message("auth.register.errors.passwordMismatch"))]
    pub password: Password,
}

/// Passes `redirect` on to the login links, for signing in once the address is confirmed.
pub async fn create(Query(target): Query<RedirectTarget>) -> Page {
    head::merge(Head::new().title("Registrieren"));

    inertia::render("Auth/Register", props! { redirect => target.redirect })
}

/// The new account signs in only once its address is confirmed.
pub async fn store(Valid(form): Valid<Registration>) -> laravel::Result<Redirect> {
    let user = match User::first_where(User::email.eq(&form.email)).await? {
        Some(user) if user.has_verified_email() => invalid!(email => "auth.register.errors.emailTaken"),
        // Taking over an unconfirmed address keeps a stranger's sign-up from locking out its owner...
        Some(mut user) => {
            update!(user {
                password: &form.password,
                is_customer: true
            })
            .await?;
            user
        }
        None => {
            create!(User {
                email: &form.email,
                password: &form.password,
            })
            .await?
        }
    };

    email_confirmations::send(&user).await?;

    Ok(Redirect::back().with("status", "auth.register.success"))
}
