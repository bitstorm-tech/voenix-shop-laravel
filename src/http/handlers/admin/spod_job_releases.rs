use laravel::db;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::models::{ProductionJob, ProductionJobPolicy, User};
use crate::support::production::spod::{self, Release};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Decision {
    NotCreated,
    Created,
}

/// What the admin found in the partner's backoffice, and the job's reference typed by hand.
#[laravel::input]
#[validate(authorize(ProductionJobPolicy::manage))]
pub struct ReleaseInput {
    pub decision: Decision,
    #[validate(max_length(128), label = "SPOD order id")]
    pub external_reference: Option<String>,
    #[validate(required)]
    pub confirmation: String,
}

/// Releases a SPOD job the submission quarantined. Releasing starts a paid production, so the
/// reference must be typed exactly, and the release is recorded with the admin.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    job: ProductionJob,
    Valid(input): Valid<ReleaseInput>,
) -> laravel::Result<Redirect> {
    if input.confirmation != job.spod_reference() {
        invalid!(confirmation => "The confirmation must be the job reference.");
    }
    let release = match input.decision {
        Decision::NotCreated => Release::NotCreated,
        Decision::Created => match input.external_reference.as_deref().map(str::trim) {
            Some(reference) if !reference.is_empty() => Release::Created {
                external_reference: reference.to_owned(),
            },
            _ => invalid!(external_reference => "The SPOD order id is required."),
        },
    };

    let toast = match spod::release(job.id, &release, admin.id).await {
        Ok(true) => "Job released. The next submission scan picks it up.",
        Ok(false) => "This job is not waiting for a release any more. The list has been reloaded.",
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(external_reference => "This SPOD order id belongs to another job.")
        }
        Err(error) => return Err(error),
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}
