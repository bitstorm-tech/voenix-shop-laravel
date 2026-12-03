use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::SpodAppearance;

/// A product photo the partner lists for a colour, or the blank front mockup the print frame is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SpodImageRole {
    Listing,
    Mockup,
}

/// One picture of a colour. A listing image keeps the partner's image id and a mockup the URL it came from,
/// so the next sync run downloads only what changed.
#[model]
pub struct SpodImage {
    pub id: i64,
    pub spod_appearance_id: i64,
    pub role: SpodImageRole,
    pub position: i32,
    pub spreadconnect_image_id: Option<String>,
    pub filename: String,
    pub source_url: Option<String>,

    #[belongs_to]
    pub spod_appearance: BelongsTo<SpodAppearance>,
}
