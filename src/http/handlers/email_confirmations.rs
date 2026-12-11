use laravel::auth::{EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::mail::AccountConfirmation;
use crate::models::User;
use crate::support::logging::error_details;

/// Asks a signed-in customer to confirm the address, or says it is done.
#[laravel::auth::page(verification_notice)]
pub async fn show(Authenticated(user): Authenticated<User>) -> Page {
    head::merge(Head::new().title("E-Mail bestätigen"));

    inertia::render(
        "Auth/ConfirmEmail",
        props! { email => &user.email, confirmed => user.has_verified_email() },
    )
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    verification: EmailVerification<User>,
) -> laravel::Result<Redirect> {
    if !user.has_verified_email() && !send(&verification, &user).await? {
        return Ok(Redirect::back().with("status", "auth.confirmEmail.resendFailed"));
    }

    Ok(Redirect::back().with("status", "auth.confirmEmail.resent"))
}

/// The mailed link can only be opened, so it confirms on GET. It works only in the session of the
/// account it was sent to: a stranger who registered the address cannot have its owner confirm it.
#[laravel::auth::page(verify_email)]
pub async fn update(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            return Ok(redirect!(show).with("status", "auth.confirmEmail.invalidLink"));
        }
        return Err(error);
    }

    Ok(Redirect::intended(show, ()))
}

pub async fn send(verification: &EmailVerification<User>, user: &User) -> laravel::Result<bool> {
    let url = verification.url(user)?;
    if let Err(error) = mail::to(user).queue(AccountConfirmation { url }).await {
        tracing::error!(error = error_details(&error), "Could not queue account confirmation");
        return Ok(false);
    }
    Ok(true)
}
