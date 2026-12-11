use laravel::auth::{Auth, MustVerifyEmail};
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{Field, RuleError, ValidationRule, invalid};

use crate::http::handlers::admin::countries;
use crate::http::handlers::production_jobs;
use crate::http::handlers::{email_confirmations, home};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Credentials {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[validate(ShopPath)]
    pub redirect: Option<String>,
}

/// Where to go after signing in, such as back to the wizard; a foreign address is dropped.
#[laravel::query]
pub struct RedirectTarget {
    #[validate(ShopPath)]
    pub redirect: Option<String>,
}

/// A path within the shop. Browsers read `//host` and `/\host` as another site, and drop tabs and
/// line breaks before doing so...
pub struct ShopPath;

impl ValidationRule for ShopPath {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(path)
                if path.starts_with('/')
                    && !path.starts_with("//")
                    && !path.chars().any(|c| c == '\\' || c.is_control()) =>
            {
                Ok(())
            }
            Some(_) => Err(field.reject("The :attribute must be a path within the shop.")),
            None => Ok(()),
        }
    }
}

#[laravel::auth::page(login)]
pub async fn create(Query(target): Query<RedirectTarget>) -> Page {
    head::merge(Head::new().title("Anmelden"));

    inertia::render("Auth/Login", props! { redirect => target.redirect })
}

/// Wrong passwords lock the account for a while, whichever address they come from; the error
/// messages are the frontend's translation keys.
pub async fn store(auth: Auth<User>, Valid(credentials): Valid<Credentials>) -> laravel::Result<Redirect> {
    let lockout = Limit::per(15, 10.minutes());
    let key = format!("login:{}", credentials.email);

    if rate_limit::check(&key, lockout).await?.is_err() {
        invalid!(email => "auth.login.errors.lockedOut");
    }

    let user = match auth.validate(&credentials.email, &credentials.password).await? {
        Some(user) => Some(user),
        None => migrate_legacy_password(&credentials).await?,
    };
    let Some(user) = user else {
        rate_limit::hit(&key, lockout).await?;
        invalid!(email => "auth.login.errors.invalid");
    };

    rate_limit::clear(&key).await?;
    auth.login(&user).await?;

    Ok(if !user.has_verified_email() {
        Redirect::intended(email_confirmations::show, ())
    } else if let Some(path) = credentials.redirect {
        Redirect::to(path)
    } else if user.is_admin {
        Redirect::intended(countries::index, ())
    } else if user.supplier_id.is_some() {
        Redirect::intended(production_jobs::index, ())
    } else {
        Redirect::intended(home::show, ())
    })
}

/// Customers taken over from the TypeScript shop keep their PBKDF2 hash until their first login,
/// which replaces it with bcrypt.
async fn migrate_legacy_password(credentials: &Credentials) -> laravel::Result<Option<User>> {
    let Some(mut user) = User::query()
        .filter(User::email.eq(&credentials.email))
        .first()
        .await?
        .filter(|user| user.password.as_str().starts_with("v1$"))
    else {
        return Ok(None);
    };

    let (password, encoded) = (
        credentials.password.as_str().to_owned(),
        user.password.as_str().to_owned(),
    );
    if !tokio::task::spawn_blocking(move || is_legacy_match(&password, &encoded)).await? {
        return Ok(None);
    }

    update!(user {
        password: &credentials.password
    })
    .await?;

    Ok(Some(user))
}

/// `v1$<iterations>$<salt>$<hash>`: PBKDF2-HMAC-SHA256 with a 32-byte hash, both Base64 with or
/// without padding; anything else never matches.
fn is_legacy_match(password: &str, encoded: &str) -> bool {
    use base64::Engine;
    use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

    const BASE64: GeneralPurpose = GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );

    let ["v1", iterations, salt, hash] = encoded.split('$').collect::<Vec<_>>()[..] else {
        return false;
    };
    if iterations.is_empty() || iterations.len() > 9 || !iterations.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(iterations @ 1..) = iterations.parse::<u32>() else {
        return false;
    };
    let (Ok(salt), Ok(hash)) = (BASE64.decode(salt), BASE64.decode(hash)) else {
        return false;
    };
    if hash.len() != 32 {
        return false;
    }

    let mut actual = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password.as_bytes(), &salt, iterations, &mut actual);

    constant_time_eq::constant_time_eq(&actual, &hash)
}

/// The shop sends its visitors back to the start page; the portals go to the login.
pub async fn destroy(auth: Auth<User>, Query(target): Query<RedirectTarget>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(match target.redirect {
        Some(path) => Redirect::to(path),
        None => redirect!(create),
    })
}
