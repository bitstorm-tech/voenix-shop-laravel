use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use crate::models::{SpodAppearance, SpodArticle};

/// One colour in one size of a SPOD article, and the printable product the partner knows it as: the
/// product type, the appearance of its colour and the size. A sync matches variants by that triple.
#[model]
pub struct SpodVariant {
    pub id: i64,
    pub spod_article_id: i64,
    pub spod_appearance_id: i64,
    pub size_label: String,
    pub product_type_id: i64,
    pub size_id: i64,
    pub spreadconnect_variant_id: String,
    pub sku: Option<String>,
    pub is_default: bool,
    pub active: bool,
    /// The partner's stock; `None` until first read, which hides the variant like `0`.
    pub spod_stock: Option<i32>,

    #[belongs_to]
    pub spod_article: BelongsTo<SpodArticle>,
    #[belongs_to]
    pub spod_appearance: BelongsTo<SpodAppearance>,
}

impl SpodVariant {
    /// The variants a customer may see and buy: active, and in stock at the partner.
    pub fn on_sale() -> Condition {
        Self::active.eq(true) & Self::spod_stock.gt(0)
    }

    /// Whether the partner can deliver it; a stock never read does not count as delivered.
    pub fn is_in_stock(&self) -> bool {
        self.spod_stock.is_some_and(|stock| stock > 0)
    }
}

#[factory(SpodVariant)]
pub struct SpodVariantFactory;

impl SpodVariantFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SpodVariant> {
        create!(SpodVariant {
            spod_article: SpodArticle::factory(),
            spod_appearance: SpodAppearance::factory(),
            size_label: "M",
            product_type_id: 812,
            size_id: fake.number(1..=1_000_000_i64),
            spreadconnect_variant_id: fake.uuid().to_string(),
            is_default: false,
            active: true,
            spod_stock: 10,
        })
    }
}
