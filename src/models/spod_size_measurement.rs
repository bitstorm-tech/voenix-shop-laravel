use laravel::model::{BelongsTo, model};
use laravel::numeric::Decimal;

use crate::models::SpodArticle;

/// The value of one letter of the size chart picture for one size, in millimetres. The partner never says
/// what a letter measures; only the picture shows it.
#[model]
pub struct SpodSizeMeasurement {
    pub id: i64,
    pub spod_article_id: i64,
    pub size_id: i64,
    pub name: String,
    pub value_mm: Decimal,

    #[belongs_to]
    pub spod_article: BelongsTo<SpodArticle>,
}
