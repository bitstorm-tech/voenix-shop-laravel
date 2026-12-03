use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::ProductionJob;

/// Whether the partner's order exists. `OutcomeUnknown` quarantines the job: two creations in a
/// row ended without an answer, and only a person looking at the backoffice can say what exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CreateState {
    #[default]
    Pending,
    Created,
    OutcomeUnknown,
}

/// `Confirmed` is this shop's own; the partner's webhook reports the other two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RemoteState {
    Confirmed,
    NeedsAction,
    Cancelled,
}

/// The partner's order of one SPOD job. Its API has no idempotency key and no lookup by this shop's
/// reference, so `external_reference`, the id the creation answered, is the only handle the order
/// will ever have, and it is written down before anything else happens to the order.
#[model]
pub struct ProductionSpodOrder {
    pub id: i64,
    pub production_job_id: i64,
    pub external_reference: Option<String>,
    #[default]
    pub create_state: CreateState,
    #[default]
    pub create_ambiguous_count: i32,
    #[default]
    pub attempt_count: i32,
    pub last_error_code: Option<String>,
    pub blocked_alerted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub confirmed_at: Option<Timestamp>,
    pub remote_state: Option<RemoteState>,

    #[belongs_to]
    pub production_job: BelongsTo<ProductionJob>,
}

/// The design uploaded for one item position of a SPOD job, so a later scan skips the upload and
/// two lines printing the same image share one design.
#[model]
pub struct ProductionSpodDesign {
    pub id: i64,
    pub production_job_id: i64,
    pub position: i32,
    pub design_id: String,
    pub created_at: Timestamp,
}
