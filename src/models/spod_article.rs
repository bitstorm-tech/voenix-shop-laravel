use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{
    ArticleCategory, ArticleSubcategory, ProductionDestination, SpodAppearance, SpodEnvironment, SpodVariant, Supplier,
    User,
};

/// An article of the print-on-demand partner Spreadconnect. A sync run of its production destination
/// creates it and owns the product: names, colours, variants, pictures, size chart, purchase price and the
/// print frame it measured on the mockup. The shop owns `active`, the category path, the position, the sales
/// price and the default variant. An article is identified by destination, environment and Spreadconnect id.
#[model]
pub struct SpodArticle {
    pub id: i64,
    pub position: i32,
    pub name: String,
    pub description_short: String,
    pub description_long: String,
    pub active: bool,
    pub article_category_id: Option<i64>,
    pub article_subcategory_id: Option<i64>,
    pub supplier_id: i64,
    pub price_id: Option<i64>,
    pub production_destination_id: i64,
    pub environment: SpodEnvironment,
    pub spreadconnect_article_id: String,
    pub synced_at: Timestamp,
    pub missing_since: Option<Timestamp>,
    pub product_type_id: i64,
    pub product_type_name: String,
    pub hotspot: Option<String>,
    pub print_frame_left_pct: Option<Decimal>,
    pub print_frame_top_pct: Option<Decimal>,
    pub print_frame_width_pct: Option<Decimal>,
    pub print_frame_height_pct: Option<Decimal>,
    pub print_mask: Option<String>,
    pub size_chart_image_filename: Option<String>,
    pub size_chart_url: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub article_category: BelongsTo<Option<ArticleCategory>>,
    #[belongs_to]
    pub article_subcategory: BelongsTo<Option<ArticleSubcategory>>,
    #[belongs_to]
    pub supplier: BelongsTo<Supplier>,
    #[belongs_to]
    pub production_destination: BelongsTo<ProductionDestination>,
    #[has_many]
    pub spod_appearances: HasMany<SpodAppearance>,
    #[has_many]
    pub spod_variants: HasMany<SpodVariant>,
}

/// Where the customer's design lies on the mockup, in percent of the mockup picture. A full-bleed frame may
/// reach past the picture's edges.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrintFrame {
    pub left_pct: Decimal,
    pub top_pct: Decimal,
    pub width_pct: Decimal,
    pub height_pct: Decimal,
}

impl SpodArticle {
    /// The folders of the public disk the pictures a sync run downloads are stored in.
    pub const LISTING_IMAGE_FOLDER: &str = "spod-listing-images";
    pub const MOCKUP_FOLDER: &str = "spod-mockups";
    pub const SIZE_CHART_FOLDER: &str = "spod-size-charts";

    pub fn print_frame(&self) -> Option<PrintFrame> {
        Some(PrintFrame {
            left_pct: self.print_frame_left_pct.clone()?,
            top_pct: self.print_frame_top_pct.clone()?,
            width_pct: self.print_frame_width_pct.clone()?,
            height_pct: self.print_frame_height_pct.clone()?,
        })
    }

    /// Locks every SPOD article until the transaction ends and answers their ids in display order.
    pub async fn lock_order() -> laravel::Result<Vec<i64>> {
        SpodArticle::query()
            .order_by(SpodArticle::position)
            .order_by(SpodArticle::id)
            .lock_for_update()
            .pluck(SpodArticle::id)
            .await
    }

    /// Numbers the SPOD articles 1..n in the order of `ids`.
    pub async fn arrange(ids: Vec<i64>) -> laravel::Result<()> {
        for (position, id) in (1..).zip(ids) {
            update!(SpodArticle::query().filter(SpodArticle::id.eq(id) & SpodArticle::position.ne(position)) {
                position,
            })
            .await?;
        }

        Ok(())
    }
}

pub struct SpodArticlePolicy;

#[policy]
impl SpodArticlePolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(SpodArticle)]
pub struct SpodArticleFactory;

impl SpodArticleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SpodArticle> {
        create!(SpodArticle {
            position: 1,
            name: fake.sentence(),
            description_short: fake.sentence(),
            description_long: fake.sentence(),
            active: false,
            supplier: Supplier::factory(),
            production_destination: ProductionDestination::factory().spod(),
            environment: SpodEnvironment::Staging,
            spreadconnect_article_id: fake.uuid().to_string(),
            synced_at: laravel::now(),
            product_type_id: 812,
            product_type_name: "Men's T-Shirt",
        })
    }

    /// A frame of 30 % × 40 % at (35 %, 20 %), measured on `MEDIUM_FRONT`.
    pub fn measured(self) -> Self {
        self.state(|article, _| {
            article
                .hotspot("MEDIUM_FRONT")
                .print_frame_left_pct("35.00".parse::<Decimal>().unwrap())
                .print_frame_top_pct("20.00".parse::<Decimal>().unwrap())
                .print_frame_width_pct("30.00".parse::<Decimal>().unwrap())
                .print_frame_height_pct("40.00".parse::<Decimal>().unwrap())
        })
    }
}
