use std::collections::{BTreeMap, HashMap};

use laravel::prelude::*;
use serde::Serialize;

use crate::models::{
    ArticleCategory, ArticleSubcategory, Mug, MugVariant, Prompt, PromptCategory, PromptSubcategory, SpodAppearance,
    SpodArticle, SpodImage, SpodImageRole, SpodSizeMeasurement, SpodVariant,
};
use crate::support::catalog::spod_variant_name;
use crate::support::pricing::{self, CalculatedPrice};

/// What anonymous visitors see. An article is visible when it is active, its category is active, and
/// it has no subcategory or an active one; a SPOD article needs an active variant in stock as well,
/// and only those are listed. The navigation is derived from the visible articles, so it never leads
/// into an empty list.
#[derive(Serialize)]
#[serde(tag = "article_type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StorefrontArticle {
    Mug(StorefrontMug),
    Spod(StorefrontSpodArticle),
}

#[derive(Serialize)]
pub struct StorefrontMug {
    id: i64,
    position: i32,
    name: String,
    description_short: String,
    description_long: String,
    category_id: i64,
    subcategory_id: Option<i64>,
    price: i64,
    regular_price: Option<i64>,
    mug_details: MugDetails,
    variants: Vec<StorefrontMugVariant>,
}

#[derive(Serialize)]
struct MugDetails {
    height_mm: Option<i32>,
    diameter_mm: Option<i32>,
    print_template_width_mm: Option<i32>,
    print_template_height_mm: Option<i32>,
    filling_quantity: Option<String>,
    dishwasher_safe: Option<bool>,
    document_format_width_mm: Option<i32>,
    document_format_height_mm: Option<i32>,
    document_format_margin_bottom_mm: Option<i32>,
}

#[derive(Serialize)]
struct StorefrontMugVariant {
    id: i64,
    name: String,
    inside_color_code: String,
    outside_color_code: String,
    is_default: bool,
    example_image_filename: Option<String>,
}

/// The partner's ids never appear: a customer must not learn that the partner exists.
#[derive(Serialize)]
pub struct StorefrontSpodArticle {
    id: i64,
    position: i32,
    name: String,
    description_short: String,
    description_long: String,
    category_id: i64,
    subcategory_id: Option<i64>,
    price: i64,
    regular_price: Option<i64>,
    product_type_name: String,
    size_chart_image_filename: Option<String>,
    size_measurements: Vec<SizeMeasurements>,
    print_frame: PrintFrame,
    print_mask: Option<String>,
    appearances: Vec<StorefrontAppearance>,
    variants: Vec<StorefrontSpodVariant>,
}

#[derive(Serialize)]
struct PrintFrame {
    left_pct: f64,
    top_pct: f64,
    width_pct: f64,
    height_pct: f64,
}

#[derive(Serialize)]
struct SizeMeasurements {
    size: String,
    measurements: Vec<Measurement>,
}

#[derive(Serialize)]
struct Measurement {
    name: String,
    value_mm: f64,
}

#[derive(Serialize)]
struct StorefrontAppearance {
    id: i64,
    color_name: String,
    color_hex: String,
    mockup_image_filename: Option<String>,
    listing_image_filenames: Vec<String>,
}

#[derive(Serialize)]
struct StorefrontSpodVariant {
    id: i64,
    name: String,
    appearance_id: i64,
    size: String,
    is_default: bool,
}

#[derive(Serialize)]
pub struct NavigationCategory {
    id: i64,
    name: String,
    position: i32,
    subcategories: Vec<NavigationSubcategory>,
}

#[derive(Serialize)]
struct NavigationSubcategory {
    id: i64,
    name: String,
    example_image_filename: Option<String>,
    position: i32,
}

/// One style as the storefront sees it; the prompt text is what the shop sells and never leaves.
#[derive(Serialize)]
pub struct StorefrontPrompt {
    id: i64,
    position: i32,
    title: String,
    category: PromptLevel,
    subcategory: Option<PromptLevel>,
    example_image_filename: Option<String>,
    price: Option<i64>,
    regular_price: Option<i64>,
}

#[derive(Serialize)]
struct PromptLevel {
    id: i64,
    name: String,
    position: i32,
}

/// Every visible article of every type, mugs first, each type in display order.
pub async fn articles() -> laravel::Result<Vec<StorefrontArticle>> {
    let mugs = visible_mugs().await?;
    let spod_articles = visible_spod_articles().await?;

    Ok(mugs
        .into_iter()
        .map(StorefrontArticle::Mug)
        .chain(spod_articles.into_iter().map(StorefrontArticle::Spod))
        .collect())
}

/// The categories and subcategories visible articles sit in, by position on both levels.
pub async fn navigation(articles: &[StorefrontArticle]) -> laravel::Result<Vec<NavigationCategory>> {
    let (category_ids, subcategory_ids): (Vec<i64>, Vec<Option<i64>>) = articles
        .iter()
        .map(|article| match article {
            StorefrontArticle::Mug(mug) => (mug.category_id, mug.subcategory_id),
            StorefrontArticle::Spod(article) => (article.category_id, article.subcategory_id),
        })
        .unzip();
    let categories = ArticleCategory::query()
        .filter(ArticleCategory::id.is_in(category_ids))
        .order_by(ArticleCategory::position)
        .order_by(ArticleCategory::id)
        .get()
        .await?;
    let mut subcategories: HashMap<i64, Vec<NavigationSubcategory>> = HashMap::new();
    for subcategory in ArticleSubcategory::query()
        .filter(ArticleSubcategory::id.is_in(subcategory_ids.into_iter().flatten().collect::<Vec<_>>()))
        .order_by(ArticleSubcategory::position)
        .order_by(ArticleSubcategory::id)
        .get()
        .await?
    {
        subcategories
            .entry(subcategory.article_category_id)
            .or_default()
            .push(NavigationSubcategory {
                id: subcategory.id,
                name: subcategory.name,
                example_image_filename: subcategory.example_image_filename,
                position: subcategory.position,
            });
    }

    Ok(categories
        .into_iter()
        .map(|category| NavigationCategory {
            subcategories: subcategories.remove(&category.id).unwrap_or_default(),
            id: category.id,
            name: category.name,
            position: category.position,
        })
        .collect())
}

/// Every visible prompt in display order: active, not archived, in an active category and, if
/// any, an active subcategory.
pub async fn prompts() -> laravel::Result<Vec<StorefrontPrompt>> {
    let prompts = Prompt::query()
        .filter(
            Prompt::active.eq(true)
                & Prompt::archived.eq(false)
                & Prompt::prompt_category.exists_where(PromptCategory::active.eq(true))
                & (Prompt::prompt_subcategory_id.is_null()
                    | Prompt::prompt_subcategory.exists_where(PromptSubcategory::active.eq(true))),
        )
        .with((Prompt::prompt_category, Prompt::prompt_subcategory))
        .order_by(Prompt::position)
        .order_by(Prompt::id)
        .get()
        .await?;
    let prices = pricing::find(&prompts.iter().filter_map(|prompt| prompt.price_id).collect::<Vec<_>>()).await?;

    Ok(prompts
        .into_iter()
        .map(|prompt| {
            let (price, regular_price) = amounts(&prices, prompt.price_id).unzip();
            StorefrontPrompt {
                category: PromptLevel {
                    id: prompt.prompt_category.id,
                    name: prompt.prompt_category.name.clone(),
                    position: prompt.prompt_category.position,
                },
                subcategory: prompt.prompt_subcategory.as_ref().map(|subcategory| PromptLevel {
                    id: subcategory.id,
                    name: subcategory.name.clone(),
                    position: subcategory.position,
                }),
                id: prompt.id,
                position: prompt.position,
                title: prompt.title,
                example_image_filename: prompt.example_image_filename,
                price,
                regular_price: regular_price.flatten(),
            }
        })
        .collect())
}

async fn visible_mugs() -> laravel::Result<Vec<StorefrontMug>> {
    let mugs = Mug::query()
        .filter(
            Mug::active.eq(true)
                & Mug::article_category.exists_where(ArticleCategory::active.eq(true))
                & (Mug::article_subcategory_id.is_null()
                    | Mug::article_subcategory.exists_where(ArticleSubcategory::active.eq(true))),
        )
        .with(Mug::mug_variants.query(|variants| {
            variants
                .filter(MugVariant::active.eq(true))
                .order_by(MugVariant::is_default.desc())
                .order_by(MugVariant::name)
                .order_by(MugVariant::id)
        }))
        .order_by(Mug::position)
        .order_by(Mug::id)
        .get()
        .await?;
    let prices = pricing::find(&mugs.iter().filter_map(|mug| mug.price_id).collect::<Vec<_>>()).await?;

    Ok(mugs
        .into_iter()
        .filter_map(|mug| {
            let (price, regular_price) = amounts(&prices, mug.price_id)?;
            Some(StorefrontMug {
                id: mug.id,
                position: mug.position,
                category_id: mug.article_category_id?,
                subcategory_id: mug.article_subcategory_id,
                price,
                regular_price,
                mug_details: MugDetails {
                    height_mm: mug.height_mm,
                    diameter_mm: mug.diameter_mm,
                    print_template_width_mm: mug.print_template_width_mm,
                    print_template_height_mm: mug.print_template_height_mm,
                    filling_quantity: mug.filling_quantity.clone(),
                    dishwasher_safe: mug.dishwasher_safe,
                    document_format_width_mm: mug.document_format_width_mm,
                    document_format_height_mm: mug.document_format_height_mm,
                    document_format_margin_bottom_mm: mug.document_format_margin_bottom_mm,
                },
                variants: mug
                    .mug_variants
                    .iter()
                    .map(|variant| StorefrontMugVariant {
                        id: variant.id,
                        name: variant.name.clone(),
                        inside_color_code: variant.inside_color_code.clone(),
                        outside_color_code: variant.outside_color_code.clone(),
                        is_default: variant.is_default,
                        example_image_filename: variant.example_image_filename.clone(),
                    })
                    .collect(),
                name: mug.name,
                description_short: mug.description_short,
                description_long: mug.description_long,
            })
        })
        .collect())
}

async fn visible_spod_articles() -> laravel::Result<Vec<StorefrontSpodArticle>> {
    let articles = SpodArticle::query()
        .filter(
            SpodArticle::active.eq(true)
                & SpodArticle::article_category.exists_where(ArticleCategory::active.eq(true))
                & (SpodArticle::article_subcategory_id.is_null()
                    | SpodArticle::article_subcategory.exists_where(ArticleSubcategory::active.eq(true)))
                & SpodArticle::spod_variants.exists_where(SpodVariant::on_sale()),
        )
        .with(SpodArticle::spod_variants.query(|variants| {
            variants
                .filter(SpodVariant::on_sale())
                .with(SpodVariant::spod_appearance.query(|appearance| {
                    appearance.with(SpodAppearance::spod_images.query(|images| images.order_by(SpodImage::position)))
                }))
        }))
        .order_by(SpodArticle::position)
        .order_by(SpodArticle::id)
        .get()
        .await?;
    let prices = pricing::find(
        &articles
            .iter()
            .filter_map(|article| article.price_id)
            .collect::<Vec<_>>(),
    )
    .await?;
    let mut measurements = size_measurements(&articles).await?;

    Ok(articles
        .into_iter()
        .filter_map(|article| {
            let (price, regular_price) = amounts(&prices, article.price_id)?;
            let frame = article.print_frame()?;
            let mut variants: Vec<&SpodVariant> = article.spod_variants.iter().collect();
            variants.sort_by_key(|variant| (variant.spod_appearance.position, variant.spod_appearance_id, variant.id));
            // A missing or sold-out default hands its role to the first variant still offered...
            let default_id = variants
                .iter()
                .find(|variant| variant.is_default)
                .or(variants.first())
                .map(|variant| variant.id);
            let mut appearances: Vec<StorefrontAppearance> = Vec::new();
            for variant in &variants {
                if appearances
                    .iter()
                    .all(|appearance| appearance.id != variant.spod_appearance_id)
                {
                    appearances.push(appearance_of(&variant.spod_appearance));
                }
            }
            Some(StorefrontSpodArticle {
                id: article.id,
                position: article.position,
                category_id: article.article_category_id?,
                subcategory_id: article.article_subcategory_id,
                price,
                regular_price,
                size_measurements: measurements.remove(&article.id).unwrap_or_default(),
                print_frame: PrintFrame {
                    left_pct: frame.left_pct.to_f64().unwrap_or_default(),
                    top_pct: frame.top_pct.to_f64().unwrap_or_default(),
                    width_pct: frame.width_pct.to_f64().unwrap_or_default(),
                    height_pct: frame.height_pct.to_f64().unwrap_or_default(),
                },
                variants: variants
                    .iter()
                    .map(|variant| StorefrontSpodVariant {
                        id: variant.id,
                        name: spod_variant_name(&variant.spod_appearance.color_name, &variant.size_label),
                        appearance_id: variant.spod_appearance_id,
                        size: variant.size_label.clone(),
                        is_default: Some(variant.id) == default_id,
                    })
                    .collect(),
                appearances,
                name: article.name,
                description_short: article.description_short,
                description_long: article.description_long,
                product_type_name: article.product_type_name,
                size_chart_image_filename: article.size_chart_image_filename,
                print_mask: article.print_mask,
            })
        })
        .collect())
}

fn appearance_of(appearance: &SpodAppearance) -> StorefrontAppearance {
    let filenames = |role| {
        appearance
            .spod_images
            .iter()
            .filter(move |image| image.role == role)
            .map(|image| image.filename.clone())
    };

    StorefrontAppearance {
        id: appearance.id,
        color_name: appearance.color_name.clone(),
        color_hex: appearance.color_hex.clone(),
        mockup_image_filename: filenames(SpodImageRole::Mockup).next(),
        listing_image_filenames: filenames(SpodImageRole::Listing).collect(),
    }
}

/// The measurements of the sizes the active variants are offered in, keyed by article id. A size
/// is labelled by its variant with the lowest id.
async fn size_measurements(articles: &[SpodArticle]) -> laravel::Result<HashMap<i64, Vec<SizeMeasurements>>> {
    let mut labels: HashMap<(i64, i64), (i64, String)> = HashMap::new();
    for variant in articles.iter().flat_map(|article| article.spod_variants.iter()) {
        let label = labels
            .entry((variant.spod_article_id, variant.size_id))
            .or_insert_with(|| (variant.id, variant.size_label.clone()));
        if variant.id < label.0 {
            *label = (variant.id, variant.size_label.clone());
        }
    }
    let rows = SpodSizeMeasurement::query()
        .filter(
            SpodSizeMeasurement::spod_article_id.is_in(articles.iter().map(|article| article.id).collect::<Vec<_>>()),
        )
        .order_by(SpodSizeMeasurement::size_id)
        .order_by(SpodSizeMeasurement::name)
        .get()
        .await?;
    let mut sizes: BTreeMap<(i64, i64), SizeMeasurements> = BTreeMap::new();
    for row in rows {
        let Some((_, label)) = labels.get(&(row.spod_article_id, row.size_id)) else {
            continue;
        };
        sizes
            .entry((row.spod_article_id, row.size_id))
            .or_insert_with(|| SizeMeasurements {
                size: label.clone(),
                measurements: Vec::new(),
            })
            .measurements
            .push(Measurement {
                name: row.name,
                value_mm: row.value_mm.to_f64().unwrap_or_default(),
            });
    }

    let mut by_article: HashMap<i64, Vec<SizeMeasurements>> = HashMap::new();
    for ((article_id, _), size) in sizes {
        by_article.entry(article_id).or_default().push(size);
    }

    Ok(by_article)
}

/// What the customer pays, and the regular price when a discount lowers it. An article that is
/// incomplete despite being active is left out rather than shown for nothing.
fn amounts(prices: &HashMap<i64, CalculatedPrice>, price_id: Option<i64>) -> Option<(i64, Option<i64>)> {
    let price = prices.get(&price_id?)?;
    let regular = price.input.discount_type.map(|_| price.regular_sales_total.gross);

    Some((price.sales_total.gross, regular))
}
