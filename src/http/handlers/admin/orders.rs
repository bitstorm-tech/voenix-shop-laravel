use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Order, OrderPolicy, ProductionJob, User};
use crate::support::orders;
use crate::support::production::{ProductionOrder, SourceError};

#[laravel::query]
pub struct Filter {
    pub email: Option<String>,
    pub order: Option<i64>,
}

/// The 50 newest orders, every order of one e-mail address, or the one order of a number, each
/// with where it stands.
pub async fn index(user: Authenticated<User>, Query(filter): Query<Filter>) -> laravel::Result<Page> {
    user.authorize(OrderPolicy::manage, ()).await?;

    let email = filter
        .email
        .map(|email| email.trim().to_owned())
        .filter(|email| !email.is_empty());
    let orders = orders::admin_list(email.as_deref(), filter.order).await?;

    head::merge(Head::new().title("Orders"));

    Ok(inertia::render(
        "Admin/Orders/Index",
        props! { orders, email, order => filter.order },
    ))
}

/// The order's timeline: its payments, production, history, and open findings. Plus the suppliers
/// a production PDF can be rendered for now; `None` when the order's lines cannot be laid out.
pub async fn show(user: Authenticated<User>, order: Order) -> laravel::Result<Page> {
    user.authorize(OrderPolicy::manage, ()).await?;

    let timeline = orders::timeline(order.id).await?;
    let production_supplier_ids = match ProductionOrder::load(order.id).await {
        Ok(production) => production.supplier_ids(),
        Err(SourceError::Unavailable) => return Err(laravel::abort(503)),
        Err(_) => None,
    };

    head::merge(Head::new().title(ProductionJob::order_label(order.id)));

    Ok(inertia::render(
        "Admin/Orders/Show",
        props! { timeline, production_supplier_ids },
    ))
}
