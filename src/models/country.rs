use laravel::auth::policy;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// A country the shop ships to. The table is the list of destinations: creating a row opens one, deleting it closes it.
#[model]
pub struct Country {
    pub id: i64,
    pub name: String,
    pub code: String,
    pub shipping_cost_cents: i32,
    pub free_shipping_threshold_cents: Option<i32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Country {
    /// The destination with this ISO 3166-1 alpha-2 code, or `None` when the shop doesn't ship there.
    pub async fn shipping_to(code: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::code.eq(code.trim().to_uppercase())).await
    }

    pub fn dial_code(&self) -> Option<String> {
        let region = phonenumber::metadata::DATABASE.by_id(&self.code)?;

        Some(format!("+{}", region.country_code()))
    }
}

pub struct CountryPolicy;

#[policy]
impl CountryPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Country)]
pub struct CountryFactory;

impl CountryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Country> {
        create!(Country {
            name: fake.country(),
            code: fake.country_code(),
            shipping_cost_cents: 490,
            free_shipping_threshold_cents: 5000,
        })
    }
}
