use laravel::auth::{MustVerifyEmail, Passwords};
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit;

use crate::mail::PasswordChanged;
use crate::models::User;

#[laravel::query]
pub struct ResetLink {
    #[default]
    pub email: String,
    /// Set in a supplier invitation, whose page invites instead of confirming a request.
    #[default]
    pub invited: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPassword {
    #[validate(required)]
    pub token: String,
    #[validate(required, email)]
    pub email: String,
    #[validate(required, password, confirmed.message("auth.resetPassword.errors.passwordMismatch"))]
    pub password: Password,
}

#[laravel::auth::page(reset_password)]
pub async fn create(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(link): Query<ResetLink>,
) -> laravel::Result<Page> {
    let valid = passwords.validate(&link.email, &token).await?.is_some();

    let title = if link.invited {
        "Passwort festlegen"
    } else {
        "Neues Passwort vergeben"
    };
    head::merge(Head::new().title(title));

    Ok(inertia::render(
        "Auth/NewPassword",
        props! { token, email => link.email, valid, invited => link.invited },
    ))
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<NewPassword>) -> laravel::Result<Redirect> {
    let mut user = passwords.reset(&form.email, &form.token, &form.password).await?;

    // The mailed link proves the address, and a password of one's own ends any lockout...
    if !user.has_verified_email() {
        update!(user {
            email_verified_at: laravel::now()
        })
        .await?;
    }
    rate_limit::clear(&format!("login:{}", user.email)).await?;

    mail::to(&user).queue(PasswordChanged).await?;

    Ok(Redirect::back().with("status", "passwordSet"))
}
