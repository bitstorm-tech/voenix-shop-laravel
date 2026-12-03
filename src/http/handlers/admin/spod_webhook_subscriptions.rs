use laravel::inertia;
use laravel::prelude::*;

use crate::models::{ProductionChannel, ProductionDestination, ProductionDestinationPolicy, User};
use crate::support::production::webhook::{self, SubscriptionProblem};
use crate::support::spod::client::SpodApi;

/// Subscribes the partner's account to every event this shop acts on, and removes this shop's
/// stale subscriptions. Repeating it is harmless.
pub async fn store(user: Authenticated<User>, destination: ProductionDestination) -> laravel::Result<Redirect> {
    user.authorize(ProductionDestinationPolicy::manage, ()).await?;
    let (ProductionChannel::Spod, Some(environment)) = (destination.channel, destination.environment) else {
        return Err(laravel::abort(404));
    };

    let toast = match webhook::register(&SpodApi::of(&destination, environment)).await {
        Ok(_) => format!("The webhooks of {} are registered.", destination.label),
        Err(problem) => problem_message(problem),
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}

pub fn problem_message(problem: SubscriptionProblem) -> String {
    match problem {
        SubscriptionProblem::NotConfigured => "PRODUCTION_SPOD_WEBHOOK_SECRET is not configured.".to_owned(),
        SubscriptionProblem::NotPublic => {
            "This deployment is not reachable over https, so there is nothing to subscribe.".to_owned()
        }
        SubscriptionProblem::Partner(error) => format!("Spreadconnect did not answer the call ({error})."),
    }
}
