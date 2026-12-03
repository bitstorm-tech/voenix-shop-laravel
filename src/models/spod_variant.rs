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

    #[belongs_to]
    pub spod_article: BelongsTo<SpodArticle>,
    #[belongs_to]
    pub spod_appearance: BelongsTo<SpodAppearance>,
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
        })
    }
}
