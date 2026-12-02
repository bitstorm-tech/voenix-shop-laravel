use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Mug;

/// One color of a mug, with the photo the storefront shows for it. A mug with variants has exactly
/// one default variant, which the storefront preselects.
#[model]
pub struct MugVariant {
    pub id: i64,
    pub mug_id: i64,
    pub name: String,
    pub inside_color_code: String,
    pub outside_color_code: String,
    pub is_default: bool,
    pub active: bool,
    pub example_image_filename: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub mug: BelongsTo<Mug>,
}

impl MugVariant {
    /// The folder of the public disk the example images are stored in.
    pub const EXAMPLE_IMAGE_FOLDER: &str = "mug-variant-example-images";

    pub fn example_image_path(filename: &str) -> String {
        format!("{}/{filename}", Self::EXAMPLE_IMAGE_FOLDER)
    }
}

#[factory(MugVariant)]
pub struct MugVariantFactory;

impl MugVariantFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<MugVariant> {
        create!(MugVariant {
            mug: Mug::factory(),
            name: fake.word(),
            inside_color_code: "#ffffff",
            outside_color_code: "#000000",
            is_default: false,
            active: true,
        })
    }
}
