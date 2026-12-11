use laravel::auth::Auth;
use laravel::prelude::*;

use crate::models::{PrintImage, User};
use crate::support::guest::GuestToken;
use crate::support::images::{self, Visibility};

/// A print image for its owner only. Somebody else's image is a `404` like a missing one, so an
/// id cannot be probed.
pub async fn show(
    auth: Auth<User>,
    Params((size, id)): Params<(String, i64)>,
    request: Request,
) -> laravel::Result<Response> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let image = PrintImage::first_where(PrintImage::id.eq(id) & PrintImage::owned_by(&owner))
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    images::response(Visibility::Private, images::width(&size)?, &image.path(), &request).await
}
