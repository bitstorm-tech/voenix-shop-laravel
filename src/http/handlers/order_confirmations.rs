use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{PaymentCause, User};
use crate::support::guest::GuestToken;
use crate::support::{orders, payments};

/// `orderId` is the parameter Mollie sends the customer back with.
#[laravel::query]
pub struct Confirmation {
    #[serde(rename = "orderId")]
    pub order_id: Option<i64>,
}

/// Where Mollie sends the customer back to. While the payment is under way, Mollie is asked, so
/// the page repairs a webhook that has not arrived yet. An order the visitor may not read is shown
/// as none at all.
pub async fn show(
    auth: Auth<User>,
    Query(confirmation): Query<Confirmation>,
    request: Request,
) -> laravel::Result<Page> {
    let owner = GuestToken::of(&request).cart_owner(auth.id().await?);
    let order = match confirmation.order_id {
        Some(order_id) => match orders::readable(&owner, order_id).await? {
            Some(order) => {
                payments::refreshed(order.id, PaymentCause::Refresh).await?;
                Some(orders::view(order.fresh().await?.unwrap_or(order)).await?)
            }
            None => None,
        },
        None => None,
    };

    head::merge(Head::new().title("Bestellbestätigung"));

    Ok(inertia::render(
        "Shop/OrderConfirmation",
        props! { order_id => confirmation.order_id, order },
    ))
}

pub fn redirect_to(order_id: i64) -> Redirect {
    Redirect::to(format!("/order-confirmation?orderId={order_id}"))
}
