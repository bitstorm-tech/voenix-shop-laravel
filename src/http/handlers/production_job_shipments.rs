use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{ProductionJob, ShippingCarrier, User};
use crate::support::production::shipping::{self, Reporter, ShipOutcome, Shipment};

/// What the reporter optionally knows about the package. There is no tracking URL: the shop
/// builds every link in its mails from its own carrier list, so a login can never put a link into
/// a mail the customer trusts.
#[laravel::input]
#[validate(anyone)]
pub struct ShipmentInput {
    pub carrier: Option<ShippingCarrier>,
    #[validate(max_length(128))]
    pub tracking_number: Option<String>,
}

/// A supplier reports its own job sent, or an admin reports any job on a supplier's behalf; the
/// customer is notified either way. A job in another state than the screen showed goes back to the
/// list with the reason.
pub async fn store(
    user: Authenticated<User>,
    job: ProductionJob,
    Valid(input): Valid<ShipmentInput>,
) -> laravel::Result<Redirect> {
    let reporter = Reporter::of(&user, &job).ok_or_else(|| laravel::abort(404))?;
    let tracking_number = input
        .tracking_number
        .map(|number| number.trim().to_owned())
        .filter(|number| !number.is_empty());
    if tracking_number
        .as_deref()
        .is_some_and(|number| number.chars().any(char::is_control))
    {
        invalid!(tracking_number => "The tracking number must not contain control characters.");
    }
    let shipment = Shipment {
        carrier: input.carrier,
        tracking_number,
        reported_carrier_name: None,
    };

    let toast = match shipping::ship(job.id, reporter, &shipment).await? {
        ShipOutcome::Shipped => "Marked as shipped. The customer has been notified by e-mail.",
        ShipOutcome::AlreadyShipped => "This job has already been shipped. The list has been reloaded.",
        ShipOutcome::NotReady => "This job is not ready to be shipped yet. The list has been reloaded.",
        ShipOutcome::NotFound => return Err(laravel::abort(404)),
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}
