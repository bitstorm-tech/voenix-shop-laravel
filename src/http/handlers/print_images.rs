use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::storage;

use crate::models::{PrintImage, User};
use crate::support::guest::GuestToken;

/// A print image for its owner only. Somebody else's image is a `404` like a missing one, so an
/// id cannot be probed.
pub async fn show(auth: Auth<User>, Params(id): Params<i64>, request: Request) -> laravel::Result<Response> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let image = PrintImage::first_where(PrintImage::id.eq(id) & PrintImage::owned_by(&owner))
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(storage::response(&image.path())?.with_header("cache-control", "private, max-age=3600"))
}
