use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{ArticleCategory, ArticleSubcategory, MugVariant, Supplier, User};

/// The shape the image generator produces for the print.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
pub enum PrintAspectRatio {
    #[default]
    #[serde(rename = "16:9")]
    Wide,
    #[serde(rename = "1:1")]
    Square,
}

/// A mug the storefront sells, in the colors of its variants. Mugs are shown by `position`, which
/// runs 1..n. The details from `height_mm` on describe the mug the production PDF is laid out
/// for: a mug has all of them or none, only the filling quantity is optional within. A visible
/// mug has a category, a price, its details and an active variant.
#[model]
pub struct Mug {
    pub id: i64,
    pub position: i32,
    pub name: String,
    pub description_short: String,
    pub description_long: String,
    pub active: bool,
    pub article_category_id: Option<i64>,
    pub article_subcategory_id: Option<i64>,
    pub supplier_id: Option<i64>,
    pub supplier_article_name: Option<String>,
    pub supplier_article_number: Option<String>,
    pub price_id: Option<i64>,
    pub print_aspect_ratio: PrintAspectRatio,
    pub height_mm: Option<i32>,
    pub diameter_mm: Option<i32>,
    pub print_template_width_mm: Option<i32>,
    pub print_template_height_mm: Option<i32>,
    pub filling_quantity: Option<String>,
    pub dishwasher_safe: Option<bool>,
    pub document_format_width_mm: Option<i32>,
    pub document_format_height_mm: Option<i32>,
    pub document_format_margin_bottom_mm: Option<i32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub article_category: BelongsTo<Option<ArticleCategory>>,
    #[belongs_to]
    pub article_subcategory: BelongsTo<Option<ArticleSubcategory>>,
    #[belongs_to]
    pub supplier: BelongsTo<Option<Supplier>>,
    #[has_many]
    pub mug_variants: HasMany<MugVariant>,
}

impl Mug {
    /// Locks every mug until the transaction ends and answers their ids in display order.
    pub async fn lock_order() -> laravel::Result<Vec<i64>> {
        Mug::query()
            .order_by(Mug::position)
            .order_by(Mug::id)
            .lock_for_update()
            .pluck(Mug::id)
            .await
    }

    /// Numbers the mugs 1..n in the order of `ids`.
    pub async fn arrange(ids: Vec<i64>) -> laravel::Result<()> {
        for (position, id) in (1..).zip(ids) {
            update!(Mug::query().filter(Mug::id.eq(id) & Mug::position.ne(position)) {
                position,
            })
            .await?;
        }

        Ok(())
    }
}

pub struct MugPolicy;

#[policy]
impl MugPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Mug)]
pub struct MugFactory;

impl MugFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Mug> {
        create!(Mug {
            position: 1,
            name: fake.sentence(),
            description_short: fake.sentence(),
            description_long: fake.sentence(),
            active: false,
            print_aspect_ratio: PrintAspectRatio::Wide,
        })
    }

    /// A mug with a category and all its details, which is what activating it needs besides a price.
    pub fn complete(self) -> Self {
        self.state(|mug, _| {
            mug.article_category(ArticleCategory::factory())
                .height_mm(95)
                .diameter_mm(82)
                .print_template_width_mm(200)
                .print_template_height_mm(80)
                .dishwasher_safe(true)
                .document_format_width_mm(210)
                .document_format_height_mm(297)
                .document_format_margin_bottom_mm(10)
        })
    }
}
