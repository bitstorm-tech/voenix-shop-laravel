use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{ProductionJobPolicy, Supplier, User};
use crate::support::production::jobs::{self, JobStatus};

#[laravel::query]
pub struct Filter {
    pub status: Option<JobStatus>,
}

/// A supplier login's own jobs: print the document, pack the items, report the shipment.
pub async fn index(user: Authenticated<User>, Query(filter): Query<Filter>) -> laravel::Result<Page> {
    user.authorize(ProductionJobPolicy::fulfill, ()).await?;

    let supplier = Supplier::find_or_fail(user.supplier_id.unwrap_or_default()).await?;
    let status = filter.status.unwrap_or_default();
    let jobs = jobs::of_supplier(supplier.id, status).await?;

    head::merge(Head::new().title("Production jobs"));

    Ok(inertia::render(
        "Supplier/ProductionJobs/Index",
        props! { supplier_name => supplier.name, status, jobs },
    ))
}
