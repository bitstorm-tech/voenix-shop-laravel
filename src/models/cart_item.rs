use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Cart, MugVariant, PrintImage, Prompt, SpodVariant};
use crate::support::catalog::{ArticleType, VariantRef};

/// One line of a cart: one variant of a mug or of a SPOD article, with the print image the
/// customer designed and the prices quoted when it was added. Lines keep their order by `position`.
#[model]
pub struct CartItem {
    pub id: i64,
    pub cart_id: i64,
    pub mug_variant_id: Option<i64>,
    pub spod_variant_id: Option<i64>,
    pub quantity: i32,
    pub price_cents: i64,
    pub prompt_id: Option<i64>,
    #[default]
    pub prompt_price_cents: i64,
    pub print_image_id: i64,
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub cart: BelongsTo<Cart>,
    #[belongs_to]
    pub mug_variant: BelongsTo<Option<MugVariant>>,
    #[belongs_to]
    pub spod_variant: BelongsTo<Option<SpodVariant>>,
    #[belongs_to]
    pub prompt: BelongsTo<Option<Prompt>>,
    #[belongs_to]
    pub print_image: BelongsTo<PrintImage>,
}

impl CartItem {
    pub const MAXIMUM_QUANTITY: i32 = 99;

    pub fn variant(&self) -> VariantRef {
        match (self.mug_variant_id, self.spod_variant_id) {
            (Some(id), _) => VariantRef::new(ArticleType::Mug, id),
            (None, Some(id)) => VariantRef::new(ArticleType::Spod, id),
            (None, None) => unreachable!("the database holds exactly one variant per cart item"),
        }
    }

    pub fn total_cents(&self) -> i64 {
        (self.price_cents + self.prompt_price_cents) * i64::from(self.quantity)
    }
}

#[factory(CartItem)]
pub struct CartItemFactory;

impl CartItemFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<CartItem> {
        create!(CartItem {
            cart: Cart::factory(),
            mug_variant: MugVariant::factory(),
            quantity: 1,
            price_cents: 1990,
            print_image: PrintImage::factory(),
            position: 1,
        })
    }
}
