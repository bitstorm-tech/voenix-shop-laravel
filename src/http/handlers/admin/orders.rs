use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Order, OrderPolicy, ProductionJob, User};
use crate::support::orders;

#[laravel::query]
pub struct Filter {
    pub email: Option<String>,
}

/// The 50 newest orders, or every order of one e-mail address, each with where it stands.
pub async fn index(user: Authenticated<User>, Query(filter): Query<Filter>) -> laravel::Result<Page> {
    user.authorize(OrderPolicy::manage, ()).await?;

    let email = filter
        .email
        .map(|email| email.trim().to_owned())
        .filter(|email| !email.is_empty());
    let orders = orders::admin_list(email.as_deref()).await?;

    head::merge(Head::new().title("Orders"));

    Ok(inertia::render("Admin/Orders/Index", props! { orders, email }))
}

/// The order's timeline: its payments, production, history, and open findings.
pub async fn show(user: Authenticated<User>, order: Order) -> laravel::Result<Page> {
    user.authorize(OrderPolicy::manage, ()).await?;

    let timeline = orders::timeline(order.id).await?;

    head::merge(Head::new().title(ProductionJob::order_label(order.id)));

    Ok(inertia::render("Admin/Orders/Show", props! { timeline }))
}
