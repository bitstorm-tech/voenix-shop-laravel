use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{
    ProductionChannel, ProductionDestination, ProductionJob, ProductionJobPolicy, ProductionSpodOrder, RemoteState,
    SpodEnvironment, User,
};
use crate::support::spod::client::{SimulatedEvent, SpodApi};

/// How many of the newest staging orders the page lists.
const LIST_LIMIT: u64 = 100;

/// A partner order of a supplier whose enabled SPOD destination is staging. The order does not
/// record its installation; the supplier's current destination stands in for it, so a call only
/// ever reaches staging.
#[derive(Serialize)]
pub struct StagingOrder {
    pub job_id: i64,
    pub order_id: i64,
    pub spod_order_id: String,
    pub remote_state: Option<RemoteState>,
    pub confirmed_at: Option<Timestamp>,
    pub shipped_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(ProductionJobPolicy::manage, ()).await?;

    let staging = staging_destinations().await?;
    let orders = ProductionSpodOrder::query()
        .with(ProductionSpodOrder::production_job)
        .filter(ProductionSpodOrder::external_reference.is_not_null())
        .order_by(ProductionSpodOrder::production_job_id.desc())
        .get()
        .await?
        .into_iter()
        .filter(|order| {
            staging
                .iter()
                .any(|destination| destination.supplier_id == order.production_job.supplier_id)
        })
        .take(LIST_LIMIT as usize)
        .map(|order| {
            let job = &order.production_job;
            StagingOrder {
                job_id: job.id,
                order_id: job.order_id,
                spod_order_id: order.external_reference.clone().unwrap_or_default(),
                remote_state: order.remote_state,
                confirmed_at: order.confirmed_at,
                shipped_at: job.shipped_at,
                created_at: job.created_at,
            }
        })
        .collect::<Vec<_>>();

    head::merge(Head::new().title("SPOD Simulation"));

    Ok(inertia::render("Admin/SpodSimulation/Index", props! { orders }))
}

#[laravel::input]
#[validate(authorize(ProductionJobPolicy::manage))]
pub struct Simulation {
    pub job_id: i64,
    pub event: SimulatedEvent,
}

/// Makes the partner send one webhook event for a staging order, like a real one; nothing here
/// writes a row.
pub async fn store(Valid(simulation): Valid<Simulation>) -> laravel::Result<Redirect> {
    let job = ProductionJob::find(simulation.job_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let reference = ProductionSpodOrder::query()
        .filter(ProductionSpodOrder::production_job_id.eq(job.id))
        .first()
        .await?
        .and_then(|order| order.external_reference);
    let destination = staging_destinations()
        .await?
        .into_iter()
        .find(|destination| destination.supplier_id == job.supplier_id);
    let (Some(reference), Some(destination)) = (reference, destination) else {
        return Err(laravel::abort(404));
    };

    let api = SpodApi::of(&destination, SpodEnvironment::Staging);
    let toast = match api.simulate(&reference, simulation.event).await {
        Ok(()) => format!(
            "Requested for {reference}. Spreadconnect sends the webhook within seconds; reload to see the result."
        ),
        Err(error) => format!("The simulation failed: Spreadconnect did not answer the call ({error})."),
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}

async fn staging_destinations() -> laravel::Result<Vec<ProductionDestination>> {
    ProductionDestination::query()
        .filter(
            ProductionDestination::channel.eq(ProductionChannel::Spod)
                & ProductionDestination::enabled.eq(true)
                & ProductionDestination::environment.eq(SpodEnvironment::Staging),
        )
        .get()
        .await
}
