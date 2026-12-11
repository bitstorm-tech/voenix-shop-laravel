use laravel::prelude::*;

use crate::support::images::{self, Visibility};

/// A public image in one of the fixed widths, for everyone.
pub async fn show(Params((size, path)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    images::response(Visibility::Public, images::width(&size)?, &path, &request).await
}
