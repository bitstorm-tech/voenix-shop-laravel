use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;

use crate::mail::AccountConfirmation;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ConfirmationRequest {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
}

/// Sends a new link to an unconfirmed address, answering alike whether or not the address has an
/// account.
pub async fn store(Valid(form): Valid<ConfirmationRequest>) -> laravel::Result<Redirect> {
    if let Some(user) = User::first_where(User::email.eq(&form.email)).await?
        && !user.has_verified_email()
    {
        send(&user).await?;
    }

    Ok(Redirect::back().with("status", "auth.resendConfirmation.success"))
}

/// Opens the mailed link, which works without signing in. Opening it confirms nothing, so a mail
/// scanner following it cannot activate an account someone else registered.
pub async fn show(user: User, request: Request) -> Page {
    let outcome = outcome(&user, &request);

    head::merge(Head::new().title("E-Mail bestätigen"));

    inertia::render("Auth/ConfirmEmail", props! { outcome })
}

pub async fn update(user: User, request: Request) -> laravel::Result<Redirect> {
    if outcome(&user, &request) == "pending" {
        update!(User::query().filter(User::id.eq(user.id) & User::email_verified_at.is_null()) {
            email_verified_at: laravel::now()
        })
        .await?;
    }

    Ok(Redirect::to(request.uri().to_string()))
}

pub async fn send(user: &User) -> laravel::Result<()> {
    let url = url::temporary_signed_route(show, 24.hours(), user.id)?;

    mail::to(user).queue(AccountConfirmation { url }).await
}

fn outcome(user: &User, request: &Request) -> &'static str {
    if !request.has_valid_signature() {
        "invalidLink"
    } else if user.has_verified_email() {
        "confirmed"
    } else {
        "pending"
    }
}
