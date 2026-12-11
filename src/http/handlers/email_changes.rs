use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;

use crate::mail::{EmailChangeConfirmation, EmailChangeNotice};
use crate::models::User;
use crate::support::logging::error_details;

#[laravel::input]
#[validate(authenticated, form = "email")]
pub struct EmailChange {
    #[transform(lowercase)]
    #[validate(
        required,
        email,
        max_length(255),
        unique(User::email).message("profile.changeEmail.errors.emailTaken")
    )]
    pub new_email: String,
    #[validate(required, current_password.message("profile.changeEmail.errors.wrongPassword"))]
    pub current_password: Password,
}

#[laravel::query]
pub struct EmailChangeLink {
    #[default]
    pub email: String,
}

/// The address changes only once the link mailed to the new address is confirmed. A new request
/// replaces the pending address, so only the latest link counts.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<EmailChange>,
) -> laravel::Result<Redirect> {
    update!(user {
        pending_email: Some(form.new_email.clone())
    })
    .await?;

    let url = url::temporary_signed_route(
        show,
        24.hours(),
        [("user", user.id.to_string()), ("email", form.new_email.clone())],
    )?;

    if let Err(error) = mail::to(form.new_email.as_str())
        .queue(EmailChangeConfirmation {
            new_email: form.new_email.clone(),
            url,
        })
        .await
    {
        tracing::error!(
            error = error_details(&error),
            "Could not queue email change confirmation"
        );
        invalid!(new_email => "profile.changeEmail.errors.mailDeliveryFailed");
    }
    if let Err(error) = mail::to(&user)
        .queue(EmailChangeNotice {
            new_email: form.new_email,
        })
        .await
    {
        tracing::error!(error = error_details(&error), "Could not queue email change notice");
    }

    Ok(Redirect::back().with("status", "profile.changeEmail.success"))
}

/// Opens the mailed link, which works without signing in. Opening it changes nothing, so a mail
/// scanner following it cannot confirm the change.
pub async fn show(user: User, Query(link): Query<EmailChangeLink>, request: Request) -> laravel::Result<Page> {
    let outcome = outcome(&user, &link.email, &request).await?;

    head::merge(Head::new().title("E-Mail-Adresse ändern"));

    Ok(inertia::render("Auth/ConfirmChangeEmail", props! { outcome }))
}

/// Confirms the pending address once; the filter on it keeps two confirmations from both applying.
pub async fn update(user: User, Query(link): Query<EmailChangeLink>, request: Request) -> laravel::Result<Redirect> {
    if outcome(&user, &link.email, &request).await? == "pending" {
        update!(User::query().filter(User::id.eq(user.id) & User::pending_email.eq(&link.email)) {
            email: &link.email,
            email_verified_at: laravel::now(),
            pending_email: None::<String>,
        })
        .await?;
    }

    Ok(Redirect::to(request.uri().to_string()))
}

/// `failed` means the new address got an account of its own after the change was requested.
async fn outcome(user: &User, email: &str, request: &Request) -> laravel::Result<&'static str> {
    Ok(if !request.has_valid_signature() {
        "invalidLink"
    } else if user.pending_email.as_deref() != Some(email) {
        if user.email == email {
            "confirmed"
        } else {
            "invalidLink"
        }
    } else if User::query().filter(User::email.eq(email)).exists().await? {
        "failed"
    } else {
        "pending"
    })
}
