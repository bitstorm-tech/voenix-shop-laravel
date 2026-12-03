use laravel::cookie::Cookie;
use laravel::prelude::*;
use laravel::str;

use crate::models::CartOwner;

const COOKIE: &str = "voenix_guest";

/// The identity of a visitor without an account: a random token in an encrypted cookie that lasts
/// 30 days. Reading it never issues one, so a passing visitor does not become a stored guest.
pub struct GuestToken {
    pub value: String,
    is_new: bool,
}

impl GuestToken {
    pub fn of(request: &Request) -> Self {
        match request.cookie(COOKIE) {
            Some(value) => Self { value, is_new: false },
            None => Self {
                value: str::random(48),
                is_new: true,
            },
        }
    }

    /// Hands a newly issued token to the browser along with the response.
    pub fn remember(&self, response: impl IntoResponse) -> Response {
        if self.is_new {
            response.with_cookie(Cookie::new(COOKIE, self.value.clone()).max_age(30.days()))
        } else {
            response.into_response()
        }
    }

    /// The cart of the signed-in customer, otherwise this guest's.
    pub fn cart_owner(&self, user_id: Option<i64>) -> CartOwner {
        CartOwner {
            user_id,
            guest_token: self.value.clone(),
        }
    }
}
