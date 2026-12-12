use std::collections::HashMap;

use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, invalid};
use serde::Serialize;

use super::filtered_list;
use crate::models::{
    ArticleCategory, ArticleSubcategory, Price, PrintFrame, SpodAppearance, SpodArticle, SpodArticlePolicy, SpodImage,
    SpodImageRole, SpodSizeMeasurement, SpodVariant, User, Vat,
};
use crate::support::pricing::{self, CalculatedPrice, PriceInput};
use crate::support::spod::sync;

/// The half of a synced article the shop owns. Everything else belongs to Spreadconnect and is
/// written by a sync run only. An omitted price keeps the stored one.
#[laravel::input(fills = SpodArticle)]
#[validate(authorize(SpodArticlePolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct SpodArticleInput {
    #[serde(default)]
    pub active: bool,
    #[validate(
        required_if_accepted(active).message("An active article requires a category."),
        required_with(article_subcategory_id),
        label = "category"
    )]
    pub article_category_id: Option<i64>,
    #[validate(label = "subcategory")]
    pub article_subcategory_id: Option<i64>,
    /// Must belong to this article and be active. Omitting it clears the default.
    #[fill(skip)]
    #[validate(
        required_if_accepted(active).message("An active article requires an active default variant."),
        label = "default variant"
    )]
    pub default_variant_id: Option<i64>,
    /// An active article needs a positive sales price, either provided or already stored.
    #[fill(skip)]
    pub price: Option<PriceInput>,
}

#[derive(Serialize)]
struct SpodArticleRow {
    #[serde(flatten)]
    article: SpodArticle,
    price: Option<CalculatedPrice>,
    example_image_filename: Option<String>,
}

#[derive(Serialize)]
struct SpodArticleDetail {
    #[serde(flatten)]
    article: SpodArticle,
    print_frame: Option<PrintFrame>,
    size_measurements: Vec<SizeMeasurements>,
}

/// The measurements of one size by the letter of the size chart picture. A size is labelled by
/// its variant with the lowest id.
#[derive(Serialize)]
struct SizeMeasurements {
    size: String,
    measurements: Vec<Measurement>,
}

#[derive(Serialize)]
struct Measurement {
    name: String,
    value_mm: Decimal,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(SpodArticlePolicy::manage, ()).await?;

    let articles = SpodArticle::query()
        .with((
            SpodArticle::article_category,
            SpodArticle::article_subcategory,
            SpodArticle::supplier,
        ))
        .with_count(SpodArticle::spod_variants)
        .order_by(SpodArticle::position)
        .order_by(SpodArticle::id)
        .get()
        .await?;
    let price_ids: Vec<i64> = articles.iter().filter_map(|article| article.price_id).collect();
    let mut prices = pricing::find(&price_ids).await?;
    let mut pictures = example_pictures(articles.iter().map(|article| article.id).collect()).await?;
    let articles: Vec<SpodArticleRow> = articles
        .into_iter()
        .map(|article| SpodArticleRow {
            price: article.price_id.and_then(|id| prices.remove(&id)),
            example_image_filename: pictures.remove(&article.id),
            article,
        })
        .collect();
    let categories = ArticleCategory::query()
        .order_by(ArticleCategory::position)
        .order_by(ArticleCategory::id)
        .get()
        .await?;
    let subcategories = ArticleSubcategory::query()
        .order_by(ArticleSubcategory::position)
        .order_by(ArticleSubcategory::id)
        .get()
        .await?;

    head::merge(Head::new().title("SPOD articles"));

    Ok(inertia::render(
        "Admin/SpodArticles/Index",
        props! { articles, categories, subcategories },
    ))
}

pub async fn edit(user: Authenticated<User>, mut article: SpodArticle) -> laravel::Result<Page> {
    user.authorize(SpodArticlePolicy::manage, ()).await?;

    article
        .load((
            SpodArticle::supplier,
            SpodArticle::spod_appearances.query(|appearances| {
                appearances
                    .order_by(SpodAppearance::position)
                    .order_by(SpodAppearance::id)
                    .with(SpodAppearance::spod_images.query(|images| images.order_by(SpodImage::position)))
            }),
            SpodArticle::spod_variants.query(|variants| {
                let colour_position = db::table("spod_appearances")
                    .select(["position"])
                    .filter(db::col("spod_appearances.id").eq(db::col("spod_variants.spod_appearance_id")));
                variants
                    .order_by(colour_position.asc())
                    .order_by(SpodVariant::spod_appearance_id)
                    .order_by(SpodVariant::id)
            }),
        ))
        .await?;
    let price = match article.price_id {
        Some(id) => pricing::find(&[id]).await?.remove(&id),
        None => None,
    };
    let size_measurements = size_measurements(&article).await?;
    let default_price = pricing::default_price().await?;
    let categories = ArticleCategory::query()
        .order_by(ArticleCategory::position)
        .order_by(ArticleCategory::id)
        .get()
        .await?;
    let subcategories = ArticleSubcategory::query()
        .order_by(ArticleSubcategory::position)
        .order_by(ArticleSubcategory::id)
        .get()
        .await?;
    let vats = Vat::query().order_by(Vat::id).get().await?;
    let article = SpodArticleDetail {
        print_frame: article.print_frame(),
        size_measurements,
        article,
    };

    head::merge(Head::new().title("Edit SPOD article"));

    Ok(inertia::render(
        "Admin/SpodArticles/Edit",
        props! { article, price, default_price, categories, subcategories, vats },
    ))
}

/// Keeps the position and the id of the price row; an article that has no price yet gets one.
pub async fn update(mut article: SpodArticle, input: ValidRequest<SpodArticleInput>) -> laravel::Result<Redirect> {
    let (input, request) = input.into_parts();
    let price = match &input.price {
        Some(price) => Some(pricing::prepare(price.clone()).await?),
        None => None,
    };
    if input.active {
        let effective = match (&price, article.price_id) {
            (Some(price), _) => Some(price.regular_sales_total.gross),
            (None, Some(id)) => pricing::find(&[id])
                .await?
                .remove(&id)
                .map(|price| price.regular_sales_total.gross),
            (None, None) => None,
        };
        if effective == Some(0) {
            invalid!(price => "An active article requires a sales price above zero.");
        }
    }

    db::transaction(async |_| {
        lock_references(&input).await?;
        article.refresh().await?;
        ensure_activatable(&article, &input).await?;
        let price_id = match (article.price_id, &price) {
            (price_id, None) => price_id,
            (Some(id), Some(price)) => {
                let mut stored = Price::find_or_fail(id).await?;
                update!(stored { ..&price.input }).await?;
                Some(id)
            }
            (None, Some(price)) => Some(create!(Price { ..&price.input }).await?.id),
        };
        update!(article { price_id, ..&input }).await?;
        // Every default is cleared first, so a swap never meets the one-default index.
        update!(SpodVariant::query().filter(SpodVariant::spod_article_id.eq(article.id)) { is_default: false }).await?;
        if let Some(id) = input.default_variant_id {
            update!(SpodVariant::query().filter(SpodVariant::id.eq(id)) { is_default: true }).await?;
        }
        Ok(())
    })
    .await?;

    inertia::flash("toast", format!("{} was saved.", article.name))?;

    Ok(filtered_list(route!(index)?, &request))
}

/// Deletes the article for good; a later sync run creates it again.
pub async fn destroy(user: Authenticated<User>, article: SpodArticle, request: Request) -> laravel::Result<Redirect> {
    user.authorize(SpodArticlePolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", article.name);
    let released = db::transaction(async |_| {
        let mut ids = SpodArticle::lock_order().await?;
        let Some(article) = article.fresh().await? else {
            return Ok(Vec::new());
        };
        let appearance_ids = SpodAppearance::query()
            .filter(SpodAppearance::spod_article_id.eq(article.id))
            .pluck(SpodAppearance::id)
            .await?;
        let mut released: Vec<(&'static str, String)> = SpodImage::query()
            .filter(SpodImage::spod_appearance_id.is_in(appearance_ids))
            .get()
            .await?
            .into_iter()
            .map(|image| match image.role {
                SpodImageRole::Listing => (SpodArticle::LISTING_IMAGE_FOLDER, image.filename),
                SpodImageRole::Mockup => (SpodArticle::MOCKUP_FOLDER, image.filename),
            })
            .collect();
        released.extend(
            article
                .size_chart_image_filename
                .clone()
                .map(|filename| (SpodArticle::SIZE_CHART_FOLDER, filename)),
        );
        ids.retain(|&id| id != article.id);
        let price_id = article.price_id;
        article.delete().await?;
        if let Some(price_id) = price_id {
            Price::query().filter(Price::id.eq(price_id)).delete().await?;
        }
        SpodArticle::arrange(ids).await?;
        Ok(released)
    })
    .await?;
    for (folder, filename) in released {
        sync::delete_unused(folder, filename).await;
    }
    inertia::flash("toast", toast)?;

    Ok(filtered_list(route!(index)?, &request))
}

/// Holds every category lock until the transaction ends, so the subcategory stays in its category.
async fn lock_references(input: &SpodArticleInput) -> laravel::Result<()> {
    let category_ids = ArticleCategory::lock_all().await?;
    let Some(category_id) = input.article_category_id else {
        return Ok(());
    };
    if !category_ids.contains(&category_id) {
        invalid!(article_category_id => "The selected category does not exist.");
    }
    let Some(subcategory_id) = input.article_subcategory_id else {
        return Ok(());
    };
    let is_in_category = ArticleSubcategory::query()
        .filter(ArticleSubcategory::id.eq(subcategory_id) & ArticleSubcategory::article_category_id.eq(category_id))
        .exists()
        .await?;
    if !is_in_category {
        invalid!(article_subcategory_id => "The selected subcategory does not belong to the category.");
    }

    Ok(())
}

/// The rules that need the stored article, all reported at once.
async fn ensure_activatable(article: &SpodArticle, input: &SpodArticleInput) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();
    if let Some(id) = input.default_variant_id {
        let is_active_variant = SpodVariant::query()
            .filter(SpodVariant::id.eq(id) & SpodVariant::spod_article_id.eq(article.id) & SpodVariant::active.eq(true))
            .exists()
            .await?;
        if !is_active_variant {
            errors.add(
                "default_variant_id",
                "The default variant is not an active variant of this article.",
            );
        }
    }
    if input.active {
        if input.price.is_none() && article.price_id.is_none() {
            errors.add("price", "An active article requires a price.");
        }
        if article.missing_since.is_some() {
            errors.add(
                "active",
                "An article that is missing at Spreadconnect cannot be activated.",
            );
        }
        if article.hotspot.is_none() {
            errors.add(
                "active",
                "An article without a measured print frame cannot be activated.",
            );
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(())
}

/// The first listing image of each article's default colour, keyed by article id.
async fn example_pictures(article_ids: Vec<i64>) -> laravel::Result<HashMap<i64, String>> {
    let defaults = SpodVariant::query()
        .filter(SpodVariant::spod_article_id.is_in(article_ids) & SpodVariant::is_default.eq(true))
        .get()
        .await?;
    let images = SpodImage::query()
        .filter(
            SpodImage::spod_appearance_id.is_in(
                defaults
                    .iter()
                    .map(|variant| variant.spod_appearance_id)
                    .collect::<Vec<_>>(),
            ) & SpodImage::role.eq(SpodImageRole::Listing),
        )
        .order_by(SpodImage::position.desc())
        .get()
        .await?;
    let firsts: HashMap<i64, String> = images
        .into_iter()
        .map(|image| (image.spod_appearance_id, image.filename))
        .collect();

    Ok(defaults
        .into_iter()
        .filter_map(|variant| {
            Some((
                variant.spod_article_id,
                firsts.get(&variant.spod_appearance_id)?.clone(),
            ))
        })
        .collect())
}

async fn size_measurements(article: &SpodArticle) -> laravel::Result<Vec<SizeMeasurements>> {
    let mut labels: HashMap<i64, String> = HashMap::new();
    for variant in article.spod_variants.iter() {
        labels
            .entry(variant.size_id)
            .or_insert_with(|| variant.size_label.clone());
    }
    let rows = SpodSizeMeasurement::query()
        .filter(SpodSizeMeasurement::spod_article_id.eq(article.id))
        .order_by(SpodSizeMeasurement::size_id)
        .order_by(SpodSizeMeasurement::name)
        .get()
        .await?;
    let mut sizes: Vec<(i64, SizeMeasurements)> = Vec::new();
    for row in rows {
        let Some(label) = labels.get(&row.size_id) else {
            continue;
        };
        if sizes.last().is_none_or(|(size_id, _)| *size_id != row.size_id) {
            sizes.push((
                row.size_id,
                SizeMeasurements {
                    size: label.clone(),
                    measurements: Vec::new(),
                },
            ));
        }
        if let Some((_, size)) = sizes.last_mut() {
            size.measurements.push(Measurement {
                name: row.name,
                value_mm: row.value_mm,
            });
        }
    }

    Ok(sizes.into_iter().map(|(_, size)| size).collect())
}
