use laravel::auth::policy;
use laravel::db::Condition;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str;
use laravel::time::Timestamp;

use crate::models::{CartOwner, User};

/// A design a customer uploaded to print, stored on the private disk. An upload made while
/// signed in keeps the guest token as well, so it stays reachable when the account is deleted.
#[model]
pub struct PrintImage {
    pub id: i64,
    pub filename: String,
    pub guest_token: Option<String>,
    pub user_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PrintImage {
    /// The folder of the default (private) disk the files are stored in.
    pub const FOLDER: &str = "print-images";

    pub fn path(&self) -> String {
        format!("{}/{}", Self::FOLDER, self.filename)
    }

    /// An image with a user belongs to that user alone; the guest token reaches only images
    /// without one, so the next person on a shared browser never sees a signed-in upload.
    pub fn owned_by(owner: &CartOwner) -> Condition {
        let by_guest = Self::user_id.is_null() & Self::guest_token.eq(&owner.guest_token);
        match owner.user_id {
            Some(user_id) => Self::user_id.eq(user_id) | by_guest,
            None => by_guest,
        }
    }
}

pub struct PrintImagePolicy;

#[policy]
impl PrintImagePolicy {
    /// Admins look at any stored image and clean up the orphans.
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(PrintImage)]
pub struct PrintImageFactory;

impl PrintImageFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<PrintImage> {
        create!(PrintImage {
            filename: format!("{}.webp", str::random(32)),
            guest_token: str::random(48),
        })
    }
}
