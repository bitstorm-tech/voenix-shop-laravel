use laravel::auth::policy;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// A VAT rate prices are calculated with. At most one is the default.
#[model]
pub struct Vat {
    pub id: i64,
    pub name: String,
    pub percent: i32,
    pub description: Option<String>,
    pub is_default: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct VatPolicy;

#[policy]
impl VatPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Vat)]
pub struct VatFactory;

impl VatFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Vat> {
        create!(Vat {
            name: fake.unique().word(),
            percent: 19,
            is_default: false,
        })
    }
}
