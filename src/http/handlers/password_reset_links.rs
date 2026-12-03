use laravel::auth::Passwords;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page};
use laravel::mail;
use laravel::prelude::*;

use crate::http::handlers::new_passwords;
use crate::mail::PasswordReset;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
}

pub async fn create() -> Page {
    head::merge(Head::new().title("Passwort vergessen"));

    inertia::render("Auth/ForgotPassword", ())
}

/// Answers alike whether or not the address has an account.
pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ForgotPassword>) -> laravel::Result<Redirect> {
    passwords
        .send_reset_link_with(&form.email, async |user, token| {
            let url = route!(new_passwords::create, token = &token, email = &user.email)?;

            mail::to(&user).queue(PasswordReset { url }).await
        })
        .await?;

    Ok(Redirect::back().with("status", "auth.forgotPassword.success"))
}
