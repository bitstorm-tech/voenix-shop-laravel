//! The writing half of a sync run: one transaction per article and one sweep at the end. Neither
//! talks to the partner nor stores a file; both happened before. Only the half of an article that
//! Spreadconnect owns is written: `active` is only ever switched off, and the category path, the
//! sales price and the default variant (except to keep it sellable) belong to the shop.

use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{
    PrintFrame, SpodAppearance, SpodArticle, SpodEnvironment, SpodImage, SpodImageRole, SpodSizeMeasurement,
    SpodVariant,
};
use crate::support::pricing;
use crate::support::spod::sync::{SyncLine, SyncWarning, SyncWarningCode};

/// A file a sync run stored, and the partner URL it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcedFile {
    pub url: String,
    pub filename: String,
}

/// What a stored article already has, so the run downloads only what differs. Keyed by the
/// partner's appearance ids. Deliberately not authoritative: `upsert` reads again under its lock.
#[derive(Default)]
pub struct StoredPictures {
    pub size_chart: Option<SourcedFile>,
    pub listing_images: HashMap<i64, Vec<(Option<String>, String)>>,
    pub mockups: HashMap<i64, SourcedFile>,
}

/// One article as the run decided to store it: judged, truncated, and its new pictures stored.
pub struct PreparedArticle {
    pub spreadconnect_article_id: String,
    pub name: String,
    pub description_short: String,
    pub description_long: String,
    pub product_type_id: i64,
    pub product_type_name: String,
    /// `None` together with the frame: the run could not measure, and the stored frame is erased.
    pub hotspot: Option<String>,
    pub print_frame: Option<PrintFrame>,
    pub print_mask: Option<String>,
    /// `None` keeps the stored size chart: unchanged, or unavailable this run.
    pub size_chart: Option<SourcedFile>,
    /// `None` keeps the stored measurements: the size chart was not answered this run.
    pub size_measurements: Option<Vec<PreparedMeasurement>>,
    /// The highest net purchase price of the variants; `None` keeps the stored price.
    pub purchase_price_cents: Option<i32>,
    pub appearances: Vec<PreparedAppearance>,
    pub variants: Vec<PreparedVariant>,
}

/// One colour in the partner's order. `listing_images: None` keeps the stored ones (none could be
/// stored); `mockup: None` keeps the stored mockup (same URL, or none could be fetched).
pub struct PreparedAppearance {
    pub spreadconnect_appearance_id: i64,
    pub color_name: String,
    pub color_hex: String,
    pub position: i32,
    pub listing_images: Option<Vec<(String, String)>>,
    pub mockup: Option<SourcedFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedMeasurement {
    pub size_id: i64,
    pub name: String,
    pub value_mm: Decimal,
}

pub struct PreparedVariant {
    pub product_type_id: i64,
    pub appearance_id: i64,
    pub size_id: i64,
    pub spreadconnect_variant_id: String,
    pub size_label: String,
    pub sku: Option<String>,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteKind {
    Created,
    Updated,
    Unchanged,
}

/// What one article's transaction turned out to be, and the files it may have left unused.
pub struct WriteOutcome {
    pub kind: WriteKind,
    pub line: SyncLine,
    pub warnings: Vec<SyncWarning>,
    pub released_listing_images: Vec<String>,
    pub released_mockups: Vec<String>,
    pub released_size_chart: Option<String>,
}

pub struct Source {
    pub destination_id: i64,
    pub environment: SpodEnvironment,
    pub supplier_id: i64,
}

async fn find(source: &Source, spreadconnect_article_id: &str) -> laravel::Result<Option<SpodArticle>> {
    SpodArticle::query()
        .filter(
            SpodArticle::production_destination_id.eq(source.destination_id)
                & SpodArticle::environment.eq(source.environment)
                & SpodArticle::spreadconnect_article_id.eq(spreadconnect_article_id),
        )
        .first()
        .await
}

/// The pictures the stored article already has, or `None` when the article is new.
pub async fn find_pictures(source: &Source, spreadconnect_article_id: &str) -> laravel::Result<Option<StoredPictures>> {
    let Some(article) = find(source, spreadconnect_article_id).await? else {
        return Ok(None);
    };
    let appearances = SpodAppearance::query()
        .filter(SpodAppearance::spod_article_id.eq(article.id))
        .get()
        .await?;
    let partner_ids: HashMap<i64, i64> = appearances
        .iter()
        .map(|appearance| (appearance.id, appearance.spreadconnect_appearance_id))
        .collect();
    let images = SpodImage::query()
        .filter(SpodImage::spod_appearance_id.is_in(partner_ids.keys().copied().collect::<Vec<_>>()))
        .order_by(SpodImage::position)
        .get()
        .await?;

    let mut pictures = StoredPictures {
        size_chart: article
            .size_chart_url
            .zip(article.size_chart_image_filename)
            .map(|(url, filename)| SourcedFile { url, filename }),
        ..StoredPictures::default()
    };
    for image in images {
        let appearance_id = partner_ids[&image.spod_appearance_id];
        match image.role {
            SpodImageRole::Mockup => {
                if let Some(url) = image.source_url {
                    pictures.mockups.insert(
                        appearance_id,
                        SourcedFile {
                            url,
                            filename: image.filename,
                        },
                    );
                }
            }
            SpodImageRole::Listing => pictures
                .listing_images
                .entry(appearance_id)
                .or_default()
                .push((image.spreadconnect_image_id, image.filename)),
        }
    }

    Ok(Some(pictures))
}

/// Writes one prepared article, or answers `None` when the row `find_pictures` had just read is
/// gone: an admin deleted it, and with it the files the run was about to reuse. The caller then
/// prepares the article again from scratch. A row that appeared meanwhile is simply updated.
pub async fn upsert(
    source: &Source,
    prepared: &PreparedArticle,
    expected_existing: bool,
) -> laravel::Result<Option<WriteOutcome>> {
    db::transaction(async |_| {
        let existing = SpodArticle::query()
            .filter(
                SpodArticle::production_destination_id.eq(source.destination_id)
                    & SpodArticle::environment.eq(source.environment)
                    & SpodArticle::spreadconnect_article_id.eq(&prepared.spreadconnect_article_id),
            )
            .lock_for_update()
            .first()
            .await?;
        match existing {
            Some(existing) => Ok(Some(update_article(existing, prepared).await?)),
            None if expected_existing => Ok(None),
            None => Ok(Some(insert_article(source, prepared).await?)),
        }
    })
    .await
}

/// Deactivates every article of the destination the listing did not contain, and every article of
/// the other environment, and stamps when it went missing. An article already marked is left
/// alone, which makes the sweep idempotent. Nothing is deleted.
pub async fn sweep(source: &Source, present: Vec<String>) -> laravel::Result<Vec<SyncLine>> {
    db::transaction(async |_| {
        let missing = SpodArticle::query()
            .filter(
                SpodArticle::production_destination_id.eq(source.destination_id)
                    & SpodArticle::missing_since.is_null()
                    & (SpodArticle::environment.ne(source.environment)
                        | SpodArticle::spreadconnect_article_id.is_not_in(present.clone())),
            )
            .order_by(SpodArticle::id)
            .lock_for_update()
            .get()
            .await?;
        let mut lines = Vec::new();
        for mut article in missing {
            update!(article {
                active: false,
                missing_since: Some(laravel::now()),
            })
            .await?;
            let deactivated = update!(SpodVariant::query().filter(
                SpodVariant::spod_article_id.eq(article.id) & SpodVariant::active.eq(true)
            ) {
                active: false,
            })
            .await?;
            lines.push(SyncLine {
                variants_deactivated: deactivated as u32,
                hotspot: None,
                print_frame: None,
                ..SyncLine::of(&article)
            });
        }
        Ok(lines)
    })
    .await
}

/// Appends a new article behind the last one. Everything the shop owns starts neutral (inactive, no
/// category, a sales price of zero), and the first sellable variant becomes the default, so the
/// article already has a picture in the admin list.
async fn insert_article(source: &Source, prepared: &PreparedArticle) -> laravel::Result<WriteOutcome> {
    let position = SpodArticle::lock_order().await?.len() as i32 + 1;
    let price_id = match prepared.purchase_price_cents {
        Some(cents) => pricing::sync_purchase_price(None, cents).await?.map(|(id, _)| id),
        None => None,
    };
    let frame = prepared.print_frame.clone();
    let article = create!(SpodArticle {
        position,
        name: &prepared.name,
        description_short: &prepared.description_short,
        description_long: &prepared.description_long,
        active: false,
        supplier_id: source.supplier_id,
        price_id,
        production_destination_id: source.destination_id,
        environment: source.environment,
        spreadconnect_article_id: &prepared.spreadconnect_article_id,
        synced_at: laravel::now(),
        product_type_id: prepared.product_type_id,
        product_type_name: &prepared.product_type_name,
        hotspot: prepared.hotspot.clone(),
        print_frame_left_pct: frame.as_ref().map(|frame| frame.left_pct.clone()),
        print_frame_top_pct: frame.as_ref().map(|frame| frame.top_pct.clone()),
        print_frame_width_pct: frame.as_ref().map(|frame| frame.width_pct.clone()),
        print_frame_height_pct: frame.as_ref().map(|frame| frame.height_pct.clone()),
        print_mask: prepared.print_mask.clone(),
        size_chart_image_filename: prepared.size_chart.as_ref().map(|chart| chart.filename.clone()),
        size_chart_url: prepared.size_chart.as_ref().map(|chart| chart.url.clone()),
    })
    .await?;
    let appearances = write_appearances(article.id, prepared).await?;
    let default = prepared.variants.iter().position(|variant| variant.active).unwrap_or(0);
    for (index, variant) in prepared.variants.iter().enumerate() {
        insert_variant(
            article.id,
            appearances.ids[&variant.appearance_id],
            variant,
            index == default,
        )
        .await?;
    }
    insert_measurements(article.id, prepared.size_measurements.as_deref().unwrap_or_default()).await?;

    Ok(WriteOutcome {
        kind: WriteKind::Created,
        line: SyncLine {
            variants_created: prepared.variants.len() as u32,
            ..SyncLine::of(&article)
        },
        warnings: Vec::new(),
        released_listing_images: Vec::new(),
        released_mockups: Vec::new(),
        released_size_chart: None,
    })
}

/// Reconciles a stored article: colours and variants first, then the article row, once, so an
/// identical run costs only the `synced_at` bump.
async fn update_article(mut existing: SpodArticle, prepared: &PreparedArticle) -> laravel::Result<WriteOutcome> {
    let id = existing.id;
    let previous_picture = example_picture(id).await?;
    let appearances = write_appearances(id, prepared).await?;
    let variants = write_variants(id, &appearances.ids, prepared).await?;
    let measurements_touched = write_measurements(id, prepared.size_measurements.as_deref()).await?;
    let warnings = settle_variants(&existing, &prepared.spreadconnect_article_id, previous_picture).await?;
    let still_sellable = SpodVariant::query()
        .filter(SpodVariant::spod_article_id.eq(id) & SpodVariant::active.eq(true))
        .exists()
        .await?;

    let size_chart_image_filename = prepared
        .size_chart
        .as_ref()
        .map(|chart| chart.filename.clone())
        .or_else(|| existing.size_chart_image_filename.clone());
    let size_chart_url = prepared
        .size_chart
        .as_ref()
        .map(|chart| chart.url.clone())
        .or_else(|| existing.size_chart_url.clone());
    let price = match prepared.purchase_price_cents {
        Some(cents) => pricing::sync_purchase_price(existing.price_id, cents).await?,
        None => None,
    };
    let changed = existing.missing_since.is_some()
        || existing.name != prepared.name
        || existing.description_short != prepared.description_short
        || existing.description_long != prepared.description_long
        || existing.product_type_id != prepared.product_type_id
        || existing.product_type_name != prepared.product_type_name
        || existing.hotspot != prepared.hotspot
        || existing.print_frame() != prepared.print_frame
        || existing.print_mask != prepared.print_mask
        || existing.size_chart_image_filename != size_chart_image_filename
        || existing.size_chart_url != size_chart_url;
    let touched = changed
        || price.is_some_and(|(_, changed)| changed)
        || appearances.touched
        || variants.touched
        || measurements_touched;
    let released_size_chart = existing
        .size_chart_image_filename
        .clone()
        .filter(|previous| Some(previous) != size_chart_image_filename.as_ref());

    let frame = prepared.print_frame.clone();
    let active = existing.active && still_sellable && frame.is_some();
    update!(existing {
        name: &prepared.name,
        description_short: &prepared.description_short,
        description_long: &prepared.description_long,
        active,
        size_chart_image_filename,
        size_chart_url,
        synced_at: laravel::now(),
        missing_since: None::<Timestamp>,
        product_type_id: prepared.product_type_id,
        product_type_name: &prepared.product_type_name,
        price_id: price.map(|(id, _)| id).or(existing.price_id),
        hotspot: prepared.hotspot.clone(),
        print_frame_left_pct: frame.as_ref().map(|frame| frame.left_pct.clone()),
        print_frame_top_pct: frame.as_ref().map(|frame| frame.top_pct.clone()),
        print_frame_width_pct: frame.as_ref().map(|frame| frame.width_pct.clone()),
        print_frame_height_pct: frame.as_ref().map(|frame| frame.height_pct.clone()),
        print_mask: prepared.print_mask.clone(),
    })
    .await?;

    Ok(WriteOutcome {
        kind: if touched || !warnings.is_empty() {
            WriteKind::Updated
        } else {
            WriteKind::Unchanged
        },
        line: SyncLine {
            variants_created: variants.created,
            variants_updated: variants.updated,
            variants_deactivated: variants.deactivated,
            ..SyncLine::of(&existing)
        },
        warnings,
        released_listing_images: appearances.released_listing_images,
        released_mockups: appearances.released_mockups,
        released_size_chart,
    })
}

struct WrittenAppearances {
    /// The row id of each colour, by the partner's appearance id.
    ids: HashMap<i64, i64>,
    touched: bool,
    released_listing_images: Vec<String>,
    released_mockups: Vec<String>,
}

/// Brings the colours in line: a new colour is inserted, a stored one rewritten when its name,
/// swatch or place changed, its mockup replaced when the run fetched a new one, and its listing
/// images rewritten when the ordered list differs. A colour the partner no longer lists keeps its
/// row and pictures; its variants go inactive instead.
async fn write_appearances(article_id: i64, prepared: &PreparedArticle) -> laravel::Result<WrittenAppearances> {
    let stored = SpodAppearance::query()
        .filter(SpodAppearance::spod_article_id.eq(article_id))
        .get()
        .await?;
    let mut written = WrittenAppearances {
        ids: stored
            .iter()
            .map(|appearance| (appearance.spreadconnect_appearance_id, appearance.id))
            .collect(),
        touched: false,
        released_listing_images: Vec::new(),
        released_mockups: Vec::new(),
    };
    let mut stored: HashMap<i64, SpodAppearance> = stored
        .into_iter()
        .map(|appearance| (appearance.spreadconnect_appearance_id, appearance))
        .collect();
    for appearance in &prepared.appearances {
        let id = match stored.remove(&appearance.spreadconnect_appearance_id) {
            None => {
                written.touched = true;
                create!(SpodAppearance {
                    spod_article_id: article_id,
                    spreadconnect_appearance_id: appearance.spreadconnect_appearance_id,
                    color_name: &appearance.color_name,
                    color_hex: &appearance.color_hex,
                    position: appearance.position,
                })
                .await?
                .id
            }
            Some(mut row) => {
                if row.color_name != appearance.color_name
                    || row.color_hex != appearance.color_hex
                    || row.position != appearance.position
                {
                    written.touched = true;
                    update!(row {
                        color_name: &appearance.color_name,
                        color_hex: &appearance.color_hex,
                        position: appearance.position,
                    })
                    .await?;
                }
                row.id
            }
        };
        written.ids.insert(appearance.spreadconnect_appearance_id, id);
        if let Some(mockup) = &appearance.mockup {
            written.touched = true;
            let mockups = SpodImage::query()
                .filter(SpodImage::spod_appearance_id.eq(id) & SpodImage::role.eq(SpodImageRole::Mockup));
            written
                .released_mockups
                .extend(mockups.clone().pluck(SpodImage::filename).await?);
            mockups.delete().await?;
            create!(SpodImage {
                spod_appearance_id: id,
                role: SpodImageRole::Mockup,
                position: 1,
                filename: &mockup.filename,
                source_url: Some(mockup.url.clone()),
            })
            .await?;
        }
        if let Some(images) = &appearance.listing_images
            && write_listing_images(id, images, &mut written.released_listing_images).await?
        {
            written.touched = true;
        }
    }

    Ok(written)
}

/// Replaces a colour's listing images when the ordered list of partner ids or files differs (a file
/// gone from the storage was downloaded again), and answers whether it wrote.
async fn write_listing_images(
    appearance_id: i64,
    images: &[(String, String)],
    released: &mut Vec<String>,
) -> laravel::Result<bool> {
    let listing = SpodImage::query()
        .filter(SpodImage::spod_appearance_id.eq(appearance_id) & SpodImage::role.eq(SpodImageRole::Listing));
    let stored = listing.clone().order_by(SpodImage::position).get().await?;
    let unchanged = stored.len() == images.len()
        && stored.iter().zip(images).all(|(row, (image_id, filename))| {
            row.spreadconnect_image_id.as_ref() == Some(image_id) && &row.filename == filename
        });
    if unchanged {
        return Ok(false);
    }
    released.extend(
        stored
            .into_iter()
            .map(|row| row.filename)
            .filter(|filename| !images.iter().any(|(_, kept)| kept == filename)),
    );
    listing.delete().await?;
    for (position, (image_id, filename)) in (1..).zip(images) {
        create!(SpodImage {
            spod_appearance_id: appearance_id,
            role: SpodImageRole::Listing,
            position,
            spreadconnect_image_id: Some(image_id.clone()),
            filename,
        })
        .await?;
    }

    Ok(true)
}

struct WrittenVariants {
    created: u32,
    updated: u32,
    deactivated: u32,
    touched: bool,
}

/// Brings the variant matrix in line, matched by the product triple: a new product is inserted, a
/// stored one rewritten when anything differs, and one the partner no longer lists goes inactive.
/// Nothing is deleted, so old orders still resolve.
async fn write_variants(
    article_id: i64,
    appearance_ids: &HashMap<i64, i64>,
    prepared: &PreparedArticle,
) -> laravel::Result<WrittenVariants> {
    let stored = SpodVariant::query()
        .filter(SpodVariant::spod_article_id.eq(article_id))
        .order_by(SpodVariant::id)
        .get()
        .await?;
    let matches = |row: &SpodVariant, variant: &PreparedVariant| {
        row.product_type_id == variant.product_type_id
            && row.spod_appearance_id == appearance_ids[&variant.appearance_id]
            && row.size_id == variant.size_id
    };
    let mut written = WrittenVariants {
        created: 0,
        updated: 0,
        deactivated: 0,
        touched: false,
    };
    for variant in &prepared.variants {
        match stored.iter().find(|row| matches(row, variant)) {
            None => {
                insert_variant(article_id, appearance_ids[&variant.appearance_id], variant, false).await?;
                written.created += 1;
            }
            Some(row)
                if row.size_label != variant.size_label
                    || row.spreadconnect_variant_id != variant.spreadconnect_variant_id
                    || row.sku != variant.sku
                    || row.active != variant.active =>
            {
                let mut row = row.clone();
                update!(row {
                    size_label: &variant.size_label,
                    spreadconnect_variant_id: &variant.spreadconnect_variant_id,
                    sku: variant.sku.clone(),
                    active: variant.active,
                })
                .await?;
                written.updated += 1;
            }
            Some(_) => {}
        }
    }
    for row in stored
        .into_iter()
        .filter(|row| row.active && !prepared.variants.iter().any(|variant| matches(row, variant)))
    {
        let mut row = row;
        update!(row { active: false }).await?;
        written.deactivated += 1;
    }
    written.touched = written.created + written.updated + written.deactivated > 0;

    Ok(written)
}

async fn insert_variant(
    article_id: i64,
    appearance_id: i64,
    variant: &PreparedVariant,
    is_default: bool,
) -> laravel::Result<()> {
    create!(SpodVariant {
        spod_article_id: article_id,
        spod_appearance_id: appearance_id,
        size_label: &variant.size_label,
        product_type_id: variant.product_type_id,
        size_id: variant.size_id,
        spreadconnect_variant_id: &variant.spreadconnect_variant_id,
        sku: variant.sku.clone(),
        is_default,
        active: variant.active,
    })
    .await?;

    Ok(())
}

/// Replaces the measurements when the prepared set differs from the stored one, and answers whether
/// it wrote. `None` keeps the stored rows.
async fn write_measurements(article_id: i64, measurements: Option<&[PreparedMeasurement]>) -> laravel::Result<bool> {
    let Some(measurements) = measurements else {
        return Ok(false);
    };
    let stored_rows = SpodSizeMeasurement::query().filter(SpodSizeMeasurement::spod_article_id.eq(article_id));
    let stored: Vec<PreparedMeasurement> = stored_rows
        .clone()
        .get()
        .await?
        .into_iter()
        .map(|row| PreparedMeasurement {
            size_id: row.size_id,
            name: row.name,
            value_mm: row.value_mm,
        })
        .collect();
    if stored.len() == measurements.len() && measurements.iter().all(|measurement| stored.contains(measurement)) {
        return Ok(false);
    }
    stored_rows.delete().await?;
    insert_measurements(article_id, measurements).await?;

    Ok(true)
}

async fn insert_measurements(article_id: i64, measurements: &[PreparedMeasurement]) -> laravel::Result<()> {
    for measurement in measurements {
        create!(SpodSizeMeasurement {
            spod_article_id: article_id,
            size_id: measurement.size_id,
            name: &measurement.name,
            value_mm: measurement.value_mm.clone(),
        })
        .await?;
    }

    Ok(())
}

/// What the finished variant matrix says about the article, as report warnings, with the one write
/// that belongs to it: a default that is no longer sellable hands its flag to the first active
/// variant. An article without any active variant keeps its default; it is not on sale anyway.
async fn settle_variants(
    existing: &SpodArticle,
    spreadconnect_article_id: &str,
    previous_picture: Option<String>,
) -> laravel::Result<Vec<SyncWarning>> {
    let id = existing.id;
    let mut warnings = Vec::new();
    let mut warn = |code, detail: String| {
        warnings.push(SyncWarning {
            code,
            spreadconnect_article_id: Some(spreadconnect_article_id.to_owned()),
            detail,
        })
    };
    let variants = SpodVariant::query()
        .filter(SpodVariant::spod_article_id.eq(id))
        .order_by(SpodVariant::id)
        .get()
        .await?;
    let default_is_active = variants.iter().any(|variant| variant.is_default && variant.active);
    let promoted = variants.iter().find(|variant| variant.active);
    if !default_is_active && let Some(promoted) = promoted {
        update!(SpodVariant::query().filter(SpodVariant::spod_article_id.eq(id)) { is_default: false }).await?;
        update!(SpodVariant::query().filter(SpodVariant::id.eq(promoted.id)) { is_default: true }).await?;
        warn(
            SyncWarningCode::DefaultVariantReplaced,
            format!("Variant {} represents article {id} now", promoted.id),
        );
    }
    if previous_picture != example_picture(id).await? {
        warn(
            SyncWarningCode::ExampleImageReplaced,
            format!("The picture of article {id} changed"),
        );
    }
    if existing.active && promoted.is_none() {
        warn(
            SyncWarningCode::ArticleLeftWithoutActiveVariant,
            format!("Article {id} was deactivated because no variant is sellable any more"),
        );
    }
    if existing.missing_since.is_some() {
        warn(
            SyncWarningCode::ArticleReappeared,
            format!("Article {id} is listed again and stays inactive until an admin activates it"),
        );
    }

    Ok(warnings)
}

/// The picture the shop shows an article with: the first listing image of its default variant's
/// colour.
pub async fn example_picture(article_id: i64) -> laravel::Result<Option<String>> {
    let Some(default) = SpodVariant::query()
        .filter(SpodVariant::spod_article_id.eq(article_id) & SpodVariant::is_default.eq(true))
        .first()
        .await?
    else {
        return Ok(None);
    };

    Ok(SpodImage::query()
        .filter(
            SpodImage::spod_appearance_id.eq(default.spod_appearance_id) & SpodImage::role.eq(SpodImageRole::Listing),
        )
        .order_by(SpodImage::position)
        .pluck(SpodImage::filename)
        .await?
        .into_iter()
        .next())
}
