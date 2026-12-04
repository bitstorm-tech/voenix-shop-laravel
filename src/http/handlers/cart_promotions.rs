use laravel::auth::Auth;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::models::{Cart, CartOwner, Promotion, PromotionReservation, User};
use crate::support::guest::GuestToken;

#[laravel::input]
#[validate(anyone)]
pub struct PromotionCode {
    #[validate(required, max_length(64))]
    pub promotion_code: String,
}

/// Checks the code before anything is written, so a refused code never replaces the applied one.
/// Only the promotion is stored; its discount is recalculated on every read.
pub async fn store(auth: Auth<User>, input: ValidRequest<PromotionCode>) -> laravel::Result<Redirect> {
    let (input, request) = input.into_parts();
    let user_id = auth.id().await?;
    let owner = GuestToken::of(&request).cart_owner(user_id);
    let cart = Cart::active(&owner).await?.ok_or_else(|| laravel::abort(404))?;
    let promotion = match Promotion::applicable(&input.promotion_code, cart.id, user_id).await? {
        Ok(promotion) => promotion,
        Err(rejection) => invalid!(promotion_code => rejection.code()),
    };

    set_promotion(&owner, Some(promotion.id)).await?;

    Ok(Redirect::back())
}

/// Also gives back the hold a checkout without an order left on the cart: reservations never
/// expire, so nothing else would free that capacity.
pub async fn destroy(auth: Auth<User>, request: Request) -> laravel::Result<Redirect> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);

    set_promotion(&owner, None).await?;

    Ok(Redirect::back())
}

async fn set_promotion(owner: &CartOwner, promotion_id: Option<i64>) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut cart = Cart::lock_active(owner).await?.ok_or_else(|| laravel::abort(404))?;
        update!(cart { promotion_id }).await?;
        if promotion_id.is_none() {
            PromotionReservation::release(cart.id).await?;
        }

        Ok(())
    })
    .await
}
