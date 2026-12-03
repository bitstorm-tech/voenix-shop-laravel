use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::mail;
use laravel::prelude::*;

use crate::mail::PasswordChanged;
use crate::models::User;

#[laravel::input]
#[validate(authenticated, form = "password")]
pub struct PasswordChange {
    #[validate(required, current_password.message("profile.changePassword.errors.wrongPassword"))]
    pub current_password: Password,
    #[validate(required, password, confirmed.message("profile.changePassword.errors.passwordMismatch"))]
    pub password: Password,
}

/// Signs every other session out, so a stolen session ends with the old password.
pub async fn update(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PasswordChange>,
) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;

    mail::to(&user).queue(PasswordChanged).await?;

    Ok(Redirect::back().with("status", "profile.changePassword.success"))
}
