use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;

use crate::mail::{EmailChangeConfirmation, EmailChangeNotice};
use crate::models::User;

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

/// The address changes only once the link mailed to the new address is opened.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EmailChange>,
) -> laravel::Result<Redirect> {
    let url = url::temporary_signed_route(
        show,
        24.hours(),
        [("user", user.id.to_string()), ("email", form.new_email.clone())],
    )?;

    mail::to(form.new_email.as_str())
        .queue(EmailChangeConfirmation {
            new_email: form.new_email.clone(),
            url,
        })
        .await?;
    mail::to(&user)
        .queue(EmailChangeNotice {
            new_email: form.new_email,
        })
        .await?;

    Ok(Redirect::back().with("status", "profile.changeEmail.success"))
}

/// Opens the mailed link, which works without signing in.
pub async fn show(mut user: User, Query(link): Query<EmailChangeLink>, request: Request) -> laravel::Result<Page> {
    let outcome = if !request.has_valid_signature() {
        "invalidLink"
    } else if user.email == link.email {
        "confirmed"
    } else if User::query().filter(User::email.eq(&link.email)).exists().await? {
        "failed"
    } else {
        update!(user {
            email: &link.email,
            email_verified_at: laravel::now()
        })
        .await?;
        "confirmed"
    };

    head::merge(Head::new().title("E-Mail-Adresse ändern"));

    Ok(inertia::render("Auth/ConfirmChangeEmail", props! { outcome }))
}
