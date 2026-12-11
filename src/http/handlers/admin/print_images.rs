use laravel::prelude::*;

use crate::models::{PrintImage, PrintImagePolicy, User};
use crate::support::images::{self, Visibility};

/// Any stored print image by its file name, with or without a row, for admins.
pub async fn show(
    user: Authenticated<User>,
    Params((size, filename)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(PrintImagePolicy::manage, ()).await?;

    let path = format!("{}/{filename}", PrintImage::FOLDER);
    images::response(Visibility::Private, images::width(&size)?, &path, &request).await
}
