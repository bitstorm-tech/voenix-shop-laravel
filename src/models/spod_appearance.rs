use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};

use crate::models::{SpodArticle, SpodImage};

/// One colour of a SPOD article, in the partner's order. It is sellable only with a readable colour value,
/// a mockup and at least one listing image.
#[model]
pub struct SpodAppearance {
    pub id: i64,
    pub spod_article_id: i64,
    pub spreadconnect_appearance_id: i64,
    pub color_name: String,
    pub color_hex: String,
    pub position: i32,

    #[belongs_to]
    pub spod_article: BelongsTo<SpodArticle>,
    #[has_many]
    pub spod_images: HasMany<SpodImage>,
}

#[factory(SpodAppearance)]
pub struct SpodAppearanceFactory;

impl SpodAppearanceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SpodAppearance> {
        create!(SpodAppearance {
            spod_article: SpodArticle::factory(),
            spreadconnect_appearance_id: fake.number(1..=1_000_000_i64),
            color_name: fake.word(),
            color_hex: "#000000",
            position: 1,
        })
    }
}
