use laravel::auth::Auth;
use laravel::db;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::carts;
use crate::models::{Cart, CartItem, CartOwner, PrintImage, User};
use crate::rules::Image;
use crate::support::catalog::{self, ArticleType, VariantRef};
use crate::support::guest::GuestToken;
use crate::support::images::{self, Visibility};

/// One designed article to buy: the print image comes with it, so a refused line never leaves
/// an image behind.
#[laravel::input]
#[validate(anyone)]
pub struct NewCartItem {
    #[validate(required, Image)]
    pub image: UploadedFile,
    pub article_type: ArticleType,
    pub article_id: i64,
    pub variant_id: i64,
    #[validate(required, between(1, 99))]
    pub quantity: i32,
    pub prompt_id: Option<i64>,
}

#[laravel::input]
#[validate(anyone)]
pub struct CartItemQuantity {
    #[validate(required, between(1, 99))]
    pub quantity: i32,
}

/// Adds a line at today's prices, which stay on it for good. The image file is stored before its
/// row: a row without its file would be a broken line forever, a file without a row is only an
/// orphan, and it is deleted again when the rows cannot be written.
pub async fn store(auth: Auth<User>, input: ValidRequest<NewCartItem>) -> laravel::Result<Response> {
    let (input, request) = input.into_parts();
    let guest = GuestToken::of(&request);
    let owner = guest.cart_owner(auth.id().await?);
    let variant = VariantRef::new(input.article_type, input.variant_id);
    let price_cents = catalog::find(&[variant])
        .await?
        .remove(&variant)
        .filter(|resolved| resolved.article_id == input.article_id)
        .and_then(|resolved| resolved.purchase_price());
    let Some(price_cents) = price_cents else {
        invalid!(variant_id => "The article variant cannot be bought.");
    };
    let prompt_price_cents = match input.prompt_id {
        Some(prompt_id) => match catalog::prompt_price(prompt_id).await? {
            Some(price) => price,
            None => invalid!(prompt_id => "The prompt cannot be used."),
        },
        None => 0,
    };

    let filename = images::store_upload(Visibility::Private, PrintImage::FOLDER, &input.image).await?;
    let added = db::transaction(async |_| {
        let image = create!(PrintImage {
            filename: filename.clone(),
            guest_token: guest.value.clone(),
            user_id: owner.user_id,
        })
        .await?;
        let line = Line {
            variant,
            quantity: input.quantity,
            price_cents,
            prompt_id: input.prompt_id,
            prompt_price_cents,
            print_image_id: image.id,
        };
        add(&owner, line).await
    })
    .await;
    if let Err(error) = added {
        let path = format!("{}/{filename}", PrintImage::FOLDER);
        if let Err(delete_error) = images::delete(Visibility::Private, &path).await {
            tracing::error!(%delete_error, filename, "an unregistered print image could not be deleted");
        }
        return Err(error);
    }

    Ok(guest.remember(redirect!(carts::show)))
}

/// Changes the quantity and refreshes both price snapshots from the current catalogs, so an
/// expired offer or a deactivated article cannot be scaled up at its old price.
pub async fn update(
    auth: Auth<User>,
    item: CartItem,
    input: ValidRequest<CartItemQuantity>,
) -> laravel::Result<Redirect> {
    let (input, request) = input.into_parts();
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);

    db::transaction(async |_| {
        let cart = locked_cart_of(&item, &owner).await?;
        let Some(mut item) = item.fresh().await? else {
            return Err(laravel::abort(404));
        };
        let variant = item.variant();
        let Some(price_cents) = catalog::find(&[variant])
            .await?
            .remove(&variant)
            .and_then(|resolved| resolved.purchase_price())
        else {
            invalid!(quantity => "This cart item is no longer available.");
        };
        let prompt_price_cents = match item.prompt_id {
            Some(prompt_id) => match catalog::prompt_price(prompt_id).await? {
                Some(price) => price,
                None => invalid!(quantity => "This cart item is no longer available."),
            },
            None => item.prompt_price_cents,
        };
        update!(item {
            quantity: input.quantity,
            price_cents,
            prompt_price_cents,
        })
        .await?;
        cart.touch().await
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(auth: Auth<User>, item: CartItem, request: Request) -> laravel::Result<Redirect> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);

    db::transaction(async |_| {
        let cart = locked_cart_of(&item, &owner).await?;
        CartItem::query().filter(CartItem::id.eq(item.id)).delete().await?;
        cart.touch().await
    })
    .await?;

    Ok(Redirect::back())
}

/// A line to append to the owner's cart, priced by the caller.
pub struct Line {
    pub variant: VariantRef,
    pub quantity: i32,
    pub price_cents: i64,
    pub prompt_id: Option<i64>,
    pub prompt_price_cents: i64,
    pub print_image_id: i64,
}

/// Appends the line to the owner's active cart, creating the cart when there is none, in the
/// caller's transaction. A line identical in everything but quantity takes the quantity instead,
/// capped at what one line may hold rather than refusing the add.
pub async fn add(owner: &CartOwner, line: Line) -> laravel::Result<()> {
    let cart = Cart::lock_or_create(owner).await?;
    let mug_variant_id = (line.variant.article_type == ArticleType::Mug).then_some(line.variant.id);
    let spod_variant_id = (line.variant.article_type == ArticleType::Spod).then_some(line.variant.id);
    let identical = cart
        .cart_items()
        .filter(
            CartItem::print_image_id.eq(line.print_image_id)
                & CartItem::price_cents.eq(line.price_cents)
                & CartItem::prompt_price_cents.eq(line.prompt_price_cents),
        )
        .get()
        .await?
        .into_iter()
        .find(|item| {
            (item.mug_variant_id, item.spod_variant_id, item.prompt_id)
                == (mug_variant_id, spod_variant_id, line.prompt_id)
        });
    if let Some(mut item) = identical {
        let quantity = (item.quantity + line.quantity).min(CartItem::MAXIMUM_QUANTITY);
        update!(item { quantity }).await?;
        return cart.touch().await;
    }
    let position = cart.cart_items().max(CartItem::position).await?.unwrap_or(0) + 1;
    create!(CartItem {
        cart_id: cart.id,
        mug_variant_id,
        spod_variant_id,
        quantity: line.quantity,
        price_cents: line.price_cents,
        prompt_id: line.prompt_id,
        prompt_price_cents: line.prompt_price_cents,
        print_image_id: line.print_image_id,
        position,
    })
    .await?;
    cart.touch().await
}

/// The caller's active cart, locked, when it holds `item`; another customer's line is a `404`.
async fn locked_cart_of(item: &CartItem, owner: &CartOwner) -> laravel::Result<Cart> {
    Cart::lock_active(owner)
        .await?
        .filter(|cart| cart.id == item.cart_id)
        .ok_or_else(|| laravel::abort(404))
}
