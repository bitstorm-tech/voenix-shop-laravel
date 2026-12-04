use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{OperationsFinding, OperationsFindingPolicy, User};
use crate::support::operations;

#[laravel::query]
pub struct Filter {
    pub resolved: Option<bool>,
}

/// The open findings, or those resolved within the last seven days, and when the last scan ran.
pub async fn index(user: Authenticated<User>, Query(filter): Query<Filter>) -> laravel::Result<Page> {
    user.authorize(OperationsFindingPolicy::view, ()).await?;

    let resolved = filter.resolved.unwrap_or(false);
    let findings = OperationsFinding::listed(resolved).await?;
    let last_scan_at = operations::last_scan_at().await?;

    head::merge(Head::new().title("Operations"));

    Ok(inertia::render(
        "Admin/Operations/Index",
        props! { findings, resolved, last_scan_at },
    ))
}
