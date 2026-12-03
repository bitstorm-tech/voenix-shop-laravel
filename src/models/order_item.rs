use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Order, PrintImage};
use crate::support::catalog::ArticleType;

/// One ordered line, a snapshot of what the customer saw: names, prices, the sales VAT rate for the
/// invoice, and the production data what is printed is laid out from. The article and its variant
/// carry no foreign key, so an order survives the deletion of what it bought; the prompt and the
/// print image stay references, which a reorder builds a new cart line from.
#[model]
pub struct OrderItem {
    pub id: i64,
    pub order_id: i64,
    pub position: i32,
    pub article_type: ArticleType,
    pub article_id: i64,
    pub variant_id: i64,
    pub article_name: String,
    pub variant_name: String,
    pub supplier_article_number: Option<String>,
    pub print_template_width_mm: Option<i32>,
    pub print_template_height_mm: Option<i32>,
    pub document_format_width_mm: Option<i32>,
    pub document_format_height_mm: Option<i32>,
    pub document_format_margin_bottom_mm: Option<i32>,
    pub spod_hotspot: Option<String>,
    pub vat_percent: i32,
    pub quantity: i32,
    pub price_cents: i64,
    #[default]
    pub prompt_price_cents: i64,
    pub prompt_id: Option<i64>,
    pub print_image_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub print_image: BelongsTo<PrintImage>,
}

#[factory(OrderItem)]
pub struct OrderItemFactory;

impl OrderItemFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<OrderItem> {
        create!(OrderItem {
            order: Order::factory(),
            position: 1,
            article_type: ArticleType::Mug,
            article_id: 1,
            variant_id: 1,
            article_name: "Tasse Klassik",
            variant_name: "Weiß",
            vat_percent: 19,
            quantity: 1,
            price_cents: 1990,
            print_image: PrintImage::factory(),
        })
    }
}
