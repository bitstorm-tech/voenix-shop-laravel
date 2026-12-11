use laravel::auth::{MustVerifyEmail, Passwords};
use laravel::inertia;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use laravel::validation::invalid;

use crate::http::handlers::admin::suppliers;
use crate::http::handlers::new_passwords;
use crate::mail::SupplierInvitation;
use crate::models::{Supplier, SupplierPolicy, User};

#[laravel::input]
#[validate(authorize(SupplierPolicy::manage))]
pub struct SupplierLoginInput {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
}

/// Lets the address sign in to the supplier portal. An existing confirmed account is linked and
/// keeps its password; anyone else is invited to choose one.
pub async fn store(
    passwords: Passwords<User>,
    supplier: Supplier,
    Valid(form): Valid<SupplierLoginInput>,
) -> laravel::Result<Redirect> {
    let needs_invitation = match User::first_where(User::email.eq(&form.email)).await? {
        Some(user) if user.supplier_id.is_some() => {
            invalid!(email => "This e-mail address already belongs to a supplier login.")
        }
        Some(mut user) if user.has_verified_email() => {
            update!(user {
                supplier_id: supplier.id
            })
            .await?;
            false
        }
        // A stranger may have registered the address; their password must not open the portal...
        Some(mut user) => {
            update!(user {
                supplier_id: supplier.id,
                email_verified_at: laravel::now(),
                password: str::random(40),
            })
            .await?;
            true
        }
        None => {
            create!(User {
                email: &form.email,
                email_verified_at: laravel::now(),
                is_customer: false,
                supplier_id: supplier.id,
                password: str::random(40),
            })
            .await?;
            true
        }
    };

    if needs_invitation {
        passwords
            .send_reset_link_with(&form.email, async |user, token| {
                let url = route!(
                    new_passwords::create,
                    token = &token,
                    email = &user.email,
                    invited = "true"
                )?;

                mail::to(&user).queue(SupplierInvitation { url }).await
            })
            .await?;
    }

    inertia::flash(
        "toast",
        format!("{} can now sign in for {}.", form.email, supplier.name),
    )?;

    Ok(redirect!(suppliers::index))
}

/// Revokes the supplier access. A login that is nothing else is deleted; an account that is also
/// a customer or an administrator stays.
pub async fn destroy(admin: Authenticated<User>, mut login: User) -> laravel::Result<Redirect> {
    admin.authorize(SupplierPolicy::manage, ()).await?;
    laravel::abort_unless(login.supplier_id.is_some(), 404)?;

    let toast = format!("{} can no longer sign in to the supplier portal.", login.email);
    if login.is_only_supplier_login() {
        login.delete().await?;
    } else {
        update!(login {
            supplier_id: None::<i64>
        })
        .await?;
    }
    inertia::flash("toast", toast)?;

    Ok(redirect!(suppliers::index))
}
