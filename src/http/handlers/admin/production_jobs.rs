use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{ProductionJobPolicy, User};
use crate::support::production::jobs::{self, JobStatus};

#[laravel::query]
pub struct Filter {
    pub status: Option<JobStatus>,
    pub supplier_id: Option<i64>,
}

/// Every supplier's jobs: download a document, report a shipment on a supplier's behalf, or
/// release a quarantined SPOD job.
pub async fn index(user: Authenticated<User>, Query(filter): Query<Filter>) -> laravel::Result<Page> {
    user.authorize(ProductionJobPolicy::manage, ()).await?;

    let status = filter.status.unwrap_or_default();
    let jobs = jobs::of_all(filter.supplier_id, status).await?;
    let suppliers = jobs::supplier_names().await?;

    head::merge(Head::new().title("Logistics"));

    Ok(inertia::render(
        "Admin/ProductionJobs/Index",
        props! { jobs, suppliers, status, supplier_id => filter.supplier_id },
    ))
}
