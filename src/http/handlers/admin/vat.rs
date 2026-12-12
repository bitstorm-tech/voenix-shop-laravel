use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{User, Vat, VatPolicy};
use crate::support::constraints;

#[laravel::input(fills = Vat)]
#[validate(authorize(VatPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct VatInput {
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
    #[validate(required, between(0, 100))]
    #[schemars(range(min = 0, max = 100))]
    pub percent: i32,
    pub description: Option<String>,
    #[serde(default)]
    pub is_default: bool,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(VatPolicy::manage, ()).await?;

    let vats = Vat::query().order_by(Vat::name).order_by(Vat::id).get().await?;

    head::merge(Head::new().title("VAT"));

    Ok(inertia::render("Admin/Vat/Index", props! { vats }))
}

pub async fn store(Valid(input): Valid<VatInput>) -> laravel::Result<Redirect> {
    let vat = or_taken(
        db::transaction(async |_| {
            if input.is_default {
                update!(Vat::query().filter(Vat::is_default.eq(true)) { is_default: false }).await?;
            }
            create!(Vat { ..input }).await
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} ({}%) was created.", vat.name, vat.percent))?;

    Ok(redirect!(index))
}

pub async fn update(mut vat: Vat, Valid(input): Valid<VatInput>) -> laravel::Result<Redirect> {
    or_taken(
        db::transaction(async |_| {
            if input.is_default {
                update!(Vat::query().filter(Vat::is_default.eq(true)).filter(Vat::id.ne(vat.id)) {
                    is_default: false,
                })
                .await?;
            }
            update!(vat { ..input }).await
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} ({}%) was saved.", vat.name, vat.percent))?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, vat: Vat) -> laravel::Result<Redirect> {
    user.authorize(VatPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", vat.name);
    match vat.delete().await {
        Err(error) if constraints::is_foreign_key_violation(&error) => {
            invalid!(vat => "This VAT entry is still used by prices and cannot be deleted.")
        }
        result => result?,
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}

// A taken name, or a concurrent second default, trips a unique index...
fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "A VAT entry with this name already exists.")
        }
        result => result,
    }
}
