use laravel::auth::{Authenticatable, RememberToken};
use laravel::db::Json;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

/// Customers register themselves; supplier logins are created by an administrator and carry the
/// supplier whose production jobs they see.
#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub pending_email: Option<String>,
    #[default]
    pub is_admin: bool,
    #[default]
    pub is_customer: bool,
    pub supplier_id: Option<i64>,
    pub shipping_address: Option<Json<PostalAddress>>,
    pub billing_address: Option<Json<PostalAddress>>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A shipping or billing address of a profile; every field is optional.
#[laravel::input]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PostalAddress {
    #[validate(max_length(100))]
    pub first_name: Option<String>,
    #[validate(max_length(100))]
    pub last_name: Option<String>,
    #[validate(max_length(200))]
    pub street: Option<String>,
    #[validate(max_length(20))]
    pub house_number: Option<String>,
    #[validate(max_length(10))]
    pub postal_code: Option<String>,
    #[validate(max_length(100))]
    pub city: Option<String>,
    #[transform(uppercase)]
    #[validate(regex(r"\A\p{L}{2}\z").message("The country must be a two-letter code."))]
    pub country: Option<String>,
    #[validate(regex(r"\A\+?[\d\s\-().\/]+\z").message("The phone is not a valid phone number."))]
    pub phone: Option<String>,
}

impl PostalAddress {
    pub fn is_blank(&self) -> bool {
        [
            &self.first_name,
            &self.last_name,
            &self.street,
            &self.house_number,
            &self.postal_code,
            &self.city,
            &self.country,
            &self.phone,
        ]
        .iter()
        .all(|field| field.is_none())
    }

    /// First and last name joined, or nothing when both are blank.
    pub fn full_name(&self) -> Option<String> {
        let parts: Vec<&str> = [&self.first_name, &self.last_name]
            .into_iter()
            .flatten()
            .map(|part| part.trim())
            .filter(|part| !part.is_empty())
            .collect();

        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

impl User {
    pub fn has_verified_email(&self) -> bool {
        self.email_verified_at.is_some()
    }

    /// Whether the account exists only to sign in to the supplier portal, so revoking that access
    /// deletes it instead of leaving a customer account behind.
    pub fn is_only_supplier_login(&self) -> bool {
        self.supplier_id.is_some() && !self.is_customer && !self.is_admin
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.is_admin(true))
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn supplier_login(self, supplier_id: i64) -> Self {
        self.state(move |user, _| user.supplier_id(supplier_id).is_customer(false))
    }
}
