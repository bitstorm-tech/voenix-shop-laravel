use laravel::auth::Auth;
use laravel::db;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;

use crate::http::handlers::cart_items::{self, Line};
use crate::models::{Order, OrderItem, PrintImage, User};
use crate::support::catalog::{self, VariantRef};
use crate::support::guest::GuestToken;

/// Puts an ordered line back into the cart as one unit at today's price. Its print image is the
/// one thing a reorder cannot replace, so an image the visitor may no longer use or whose file is
/// gone refuses the reorder. A line of somebody else's order is a 404.
pub async fn store(auth: Auth<User>, Params(id): Params<i64>, request: Request) -> laravel::Result<Response> {
    let guest = GuestToken::of(&request);
    let owner = guest.cart_owner(auth.id().await?);
    let ordered = OrderItem::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    if Order::first_where(Order::id.eq(ordered.order_id) & Order::readable_by(&owner))
        .await?
        .is_none()
    {
        return Err(laravel::abort(404));
    }
    let image =
        PrintImage::first_where(PrintImage::id.eq(ordered.print_image_id) & PrintImage::owned_by(&owner)).await?;
    let Some(image) = image else {
        invalid!(order_item => "CART_IMAGE_UNAVAILABLE");
    };
    if storage::missing(&image.path()).await? {
        invalid!(order_item => "CART_IMAGE_UNAVAILABLE");
    }
    let variant = VariantRef::new(ordered.article_type, ordered.variant_id);
    let price_cents = catalog::find(&[variant])
        .await?
        .remove(&variant)
        .filter(|resolved| resolved.article_id == ordered.article_id)
        .and_then(|resolved| resolved.purchase_price());
    let prompt_price_cents = match ordered.prompt_id {
        Some(prompt_id) => catalog::prompt_price(prompt_id).await?,
        None => Some(0),
    };
    let (Some(price_cents), Some(prompt_price_cents)) = (price_cents, prompt_price_cents) else {
        invalid!(order_item => "CART_ITEM_UNAVAILABLE");
    };

    let line = Line {
        variant,
        quantity: 1,
        price_cents,
        prompt_id: ordered.prompt_id,
        prompt_price_cents,
        print_image_id: image.id,
    };
    db::transaction(async |_| cart_items::add(&owner, line).await).await?;

    Ok(guest.remember(Redirect::back()))
}
