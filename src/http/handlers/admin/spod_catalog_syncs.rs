use laravel::inertia;
use laravel::prelude::*;

use super::production_destinations;
use crate::models::{ProductionDestination, ProductionDestinationPolicy, User};
use crate::support::spod::sync::{self, StartRefusal};

/// Starts a sync of the destination's Spreadconnect catalog; the destinations page follows it.
pub async fn store(user: Authenticated<User>, destination: ProductionDestination) -> laravel::Result<Redirect> {
    user.authorize(ProductionDestinationPolicy::manage, ()).await?;

    let toast = match sync::start(&destination).await? {
        Ok(()) => format!("The sync of {} was started.", destination.label),
        Err(StartRefusal::NotSpreadconnect) => "Only Spreadconnect destinations can be synced.".to_owned(),
        Err(StartRefusal::AlreadyRunning) => "A sync is already running for this destination.".to_owned(),
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(production_destinations::index))
}
