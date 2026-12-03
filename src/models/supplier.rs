use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Country, User};

/// A producer the shop sources articles from. Names are deliberately not unique.
#[model]
pub struct Supplier {
    pub id: i64,
    pub name: String,
    pub title: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub street: Option<String>,
    pub house_number: Option<String>,
    pub city: Option<String>,
    pub postal_code: Option<String>,
    pub country_id: Option<i64>,
    pub phone_number1: Option<String>,
    pub phone_number2: Option<String>,
    pub phone_number3: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub country: BelongsTo<Option<Country>>,
    /// The users who sign in to the supplier portal for this supplier.
    #[has_many]
    pub logins: HasMany<User>,
}

pub struct SupplierPolicy;

#[policy]
impl SupplierPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Supplier)]
pub struct SupplierFactory;

impl SupplierFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Supplier> {
        create!(Supplier {
            name: fake.company(),
            city: fake.city(),
        })
    }
}
