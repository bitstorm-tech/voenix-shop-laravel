use laravel::model::{BelongsTo, model};
use serde::Serialize;

use crate::models::ProductionJob;

/// One line a job was split with: what the supplier packs, written once and never changed. It
/// carries no price, because a supplier never sees one.
#[model]
pub struct ProductionJobItem {
    pub id: i64,
    pub production_job_id: i64,
    pub position: i32,
    pub article_name: String,
    pub variant_name: String,
    pub supplier_article_number: Option<String>,
    pub quantity: i32,

    #[belongs_to]
    #[serde(skip)]
    pub production_job: BelongsTo<ProductionJob>,
}

/// A packing line as both job screens show it.
#[derive(Clone, Debug, Serialize)]
pub struct PackingLine {
    pub article_name: String,
    pub variant_name: String,
    pub supplier_article_number: Option<String>,
    pub quantity: i32,
}

impl From<&ProductionJobItem> for PackingLine {
    fn from(item: &ProductionJobItem) -> Self {
        Self {
            article_name: item.article_name.clone(),
            variant_name: item.variant_name.clone(),
            supplier_article_number: item.supplier_article_number.clone(),
            quantity: item.quantity,
        }
    }
}
