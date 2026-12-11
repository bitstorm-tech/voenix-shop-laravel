//! One sync run of one Spreadconnect destination: read the whole listing or give up; per article
//! judge it, calibrate its product type, resolve its colours and pictures, and write it in a
//! transaction of its own; mark what the listing no longer contains; delete the files nothing
//! refers to any more. Everything that talks to the partner happens before a transaction opens,
//! and nothing the partner wrote reaches a log line.

use std::collections::{HashMap, HashSet};

use laravel::cache;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::jobs::SyncSpodCatalog;
use crate::models::{PrintFrame, ProductionChannel, ProductionDestination, SpodArticle, SpodEnvironment, SpodImage};
use crate::support::example_images;
use crate::support::images::{self, Visibility};
use crate::support::logging::error_details;
use crate::support::spod::calibration::{Calibration, Calibrator};
use crate::support::spod::client::{
    self, CatalogArticle, CatalogVariant, PAGE_LIMIT, SizeChart, SpodApi, SpodError, parse_color_hex,
};
use crate::support::spod::sync_store::{
    self, PreparedAppearance, PreparedArticle, PreparedMeasurement, PreparedVariant, Source, SourcedFile,
    StoredPictures, WriteKind,
};

/// The colour a variant wears when the partner's colour value is not one: a neutral grey.
const FALLBACK_COLOR_HEX: &str = "#cccccc";
/// More pages than any merchant catalog has; reaching it means the paging never converged.
const MAX_PAGES: usize = 100;
/// The width of every Spreadconnect id column.
const SPREADCONNECT_ID_MAX: usize = 64;
const URL_MAX: usize = 1024;
const NAME_MAX: usize = 255;
const DESCRIPTION_SHORT_MAX: usize = 1000;
const DESCRIPTION_LONG_MAX: usize = 5000;
const COLOR_NAME_MAX: usize = 64;
const SIZE_LABEL_MAX: usize = 64;
const SKU_MAX: usize = 128;
const MEASUREMENT_NAME_MAX: usize = 32;
/// A purchase price no garment costs; it guards the 32-bit cent columns of the price.
const PURCHASE_CENTS_LIMIT: i64 = 10_000_000;
/// The first value `numeric(6, 1)` cannot hold.
const MEASUREMENT_MM_LIMIT: f64 = 100_000.0;
/// How long a run holds its lock without a heartbeat, so a run whose worker died shows as stopped.
const LOCK_MINUTES: i64 = 5;
/// How often a living run refreshes its lock, whatever single call it is waiting on.
const HEARTBEAT_SECONDS: i64 = 60;

/// What the admin polls: whether a run is going on, how far it got, and how the last one ended.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SyncState {
    pub progress: Option<SyncProgress>,
    pub report: Option<SyncReport>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SyncPhase {
    Listing,
    Articles,
    Sweeping,
}

/// A running run as far as it got. `Articles` works through the listing one article at a time.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncProgress {
    /// The installation the run reads, which the destination may have switched since. Missing in
    /// a state saved before it was recorded.
    #[serde(default)]
    pub environment: Option<SpodEnvironment>,
    pub phase: SyncPhase,
    pub started_at: Timestamp,
    pub fetched_articles: usize,
    pub processed_articles: usize,
    pub current_article: Option<String>,
    #[serde(flatten)]
    pub lists: SyncLists,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SyncStatus {
    Completed,
    Failed,
    /// The run broke or its worker died; what it did so far is in the lists, the cause in the log.
    Stopped,
}

/// What one run did, as a diff: every article it saw is in exactly one of the five lists. `Failed`
/// means the listing could not be read to the end; nothing was written then.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncReport {
    #[serde(default)]
    pub environment: Option<SpodEnvironment>,
    pub status: SyncStatus,
    pub failure: Option<SpodError>,
    pub started_at: Timestamp,
    pub finished_at: Timestamp,
    pub fetched_articles: usize,
    #[serde(flatten)]
    pub lists: SyncLists,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SyncLists {
    pub created: Vec<SyncLine>,
    pub updated: Vec<SyncLine>,
    pub unchanged: Vec<SyncLine>,
    pub deactivated: Vec<SyncLine>,
    pub failed: Vec<SyncLine>,
    pub warnings: Vec<SyncWarning>,
}

/// One article in one of the report's lists; `article_id` is `None` when it never became a row.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SyncLine {
    pub article_id: Option<i64>,
    pub spreadconnect_article_id: String,
    pub name: String,
    pub variants_created: u32,
    pub variants_updated: u32,
    pub variants_deactivated: u32,
    pub hotspot: Option<String>,
    pub print_frame: Option<PrintFrame>,
}

impl SyncLine {
    pub fn of(article: &SpodArticle) -> Self {
        Self {
            article_id: Some(article.id),
            spreadconnect_article_id: article.spreadconnect_article_id.clone(),
            name: article.name.clone(),
            hotspot: article.hotspot.clone(),
            print_frame: article.print_frame(),
            ..Self::default()
        }
    }
}

/// One thing the run degraded; the detail names ids, never partner text.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncWarning {
    pub code: SyncWarningCode,
    pub spreadconnect_article_id: Option<String>,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SyncWarningCode {
    MixedProductTypes,
    TitleTruncated,
    DescriptionTruncated,
    ArticleWithoutVariants,
    SpodIdUnusable,
    ColorNameDuplicate,
    ColorValueUnreadable,
    ColorWithoutImage,
    ImageDownloadFailed,
    MockupUnavailable,
    CalibrationFailed,
    CalibrationUnavailable,
    SizeChartUnavailable,
    DefaultVariantReplaced,
    ExampleImageReplaced,
    ArticleLeftWithoutActiveVariant,
    ArticleReappeared,
}

/// Why a sync could not be started.
#[derive(Debug, PartialEq, Eq)]
pub enum StartRefusal {
    NotSpreadconnect,
    AlreadyRunning,
}

/// The state of the destination's runs. Progress without a held lock belongs to a run that broke.
pub async fn state(destination_id: i64) -> laravel::Result<SyncState> {
    // The lock is read first: a run saves its last state before it releases the lock...
    let running = cache::lock(&lock_key(destination_id), LOCK_MINUTES.minutes())?
        .is_locked()
        .await?;
    let mut state: SyncState = cache::get(&state_key(destination_id)).await?.unwrap_or_default();
    if !running && let Some(progress) = state.progress.take() {
        state.report = Some(SyncReport {
            environment: progress.environment,
            status: SyncStatus::Stopped,
            failure: None,
            started_at: progress.started_at,
            finished_at: laravel::now().into(),
            fetched_articles: progress.fetched_articles,
            lists: progress.lists,
        });
    }

    Ok(state)
}

/// Starts a run of the destination in the background. A run can outlast any request, so the admin
/// polls `state` instead of waiting.
pub async fn start(destination: &ProductionDestination) -> laravel::Result<Result<(), StartRefusal>> {
    if destination.channel != ProductionChannel::Spod || destination.environment.is_none() {
        return Ok(Err(StartRefusal::NotSpreadconnect));
    }
    let lock = cache::lock(&lock_key(destination.id), LOCK_MINUTES.minutes())?;
    if !lock.acquire().await? {
        return Ok(Err(StartRefusal::AlreadyRunning));
    }
    let state = SyncState {
        progress: Some(SyncProgress {
            environment: destination.environment,
            phase: SyncPhase::Listing,
            started_at: laravel::now().into(),
            fetched_articles: 0,
            processed_articles: 0,
            current_article: None,
            lists: SyncLists::default(),
        }),
        report: None,
    };
    save(destination.id, &state).await?;
    SyncSpodCatalog {
        production_destination_id: destination.id,
        owner: lock.owner().to_owned(),
    }
    .dispatch()
    .await?;

    Ok(Ok(()))
}

/// Runs the sync the job was dispatched for while keeping the lock `start` took, and releases it
/// however the run ends. A broken run leaves its progress behind, which `state` reports as stopped.
pub async fn run(destination_id: i64, owner: &str) -> laravel::Result<()> {
    let lock = cache::restore_lock(&lock_key(destination_id), owner)?;
    let result = laravel::task::select! {
        biased;
        lost = keep_alive(&lock) => Err(lost),
        result = reconcile(destination_id) => result,
    };
    lock.release().await?;

    result
}

async fn reconcile(destination_id: i64) -> laravel::Result<()> {
    let destination = ProductionDestination::find_or_fail(destination_id).await?;
    let environment = destination
        .environment
        .ok_or_else(|| laravel::Error::msg("a Spreadconnect destination without an environment"))?;
    let api = SpodApi::of(&destination, environment);
    let source = Source {
        destination_id,
        environment,
        supplier_id: destination.supplier_id,
    };
    let report = Run::new(&api, &source).reconcile().await?;

    save(
        destination_id,
        &SyncState {
            progress: None,
            report: Some(report),
        },
    )
    .await
}

/// Refreshes the lock until the run ends, and gives up once it expired: a job that waited in the
/// queue longer than the lock lives must not run beside a newer one.
async fn keep_alive(lock: &cache::Lock) -> laravel::Error {
    loop {
        match lock.refresh_for(LOCK_MINUTES.minutes()).await {
            Ok(true) => laravel::task::sleep(HEARTBEAT_SECONDS.seconds()).await,
            Ok(false) => return laravel::Error::msg("the catalog sync lost its lock"),
            Err(error) => return error,
        }
    }
}

async fn save(destination_id: i64, state: &SyncState) -> laravel::Result<()> {
    cache::put(&state_key(destination_id), state, 30.days()).await
}

fn state_key(destination_id: i64) -> String {
    format!("spod-catalog-sync:{destination_id}")
}

fn lock_key(destination_id: i64) -> String {
    format!("spod-catalog-sync-lock:{destination_id}")
}

/// One colour as the run resolved it; `minted` are the files this attempt stored, nothing reused.
struct ResolvedColor {
    prepared: PreparedAppearance,
    sellable: bool,
    minted: Vec<String>,
    minted_mockup: Option<String>,
}

struct Run<'a> {
    api: &'a SpodApi,
    source: &'a Source,
    calibrator: Calibrator<'a>,
    started_at: Timestamp,
    phase: SyncPhase,
    fetched_articles: usize,
    processed_articles: usize,
    current_article: Option<String>,
    lists: SyncLists,
    /// The size chart answer per product type, `None` when it was not answered.
    size_charts: HashMap<i64, Option<SizeChart>>,
    /// The stored size chart picture per product type, `None` when none could be stored.
    size_chart_files: HashMap<i64, Option<String>>,
}

impl<'a> Run<'a> {
    fn new(api: &'a SpodApi, source: &'a Source) -> Self {
        Self {
            api,
            source,
            calibrator: Calibrator::new(api),
            started_at: laravel::now().into(),
            phase: SyncPhase::Listing,
            fetched_articles: 0,
            processed_articles: 0,
            current_article: None,
            lists: SyncLists::default(),
            size_charts: HashMap::new(),
            size_chart_files: HashMap::new(),
        }
    }

    async fn reconcile(mut self) -> laravel::Result<SyncReport> {
        let articles = match self.list_articles().await {
            Ok(articles) => articles,
            Err(error) => return Ok(self.report(Some(error))),
        };
        self.fetched_articles = articles.len();
        self.phase = SyncPhase::Articles;
        for article in &articles {
            self.current_article = Some(article.title.clone());
            self.publish().await?;
            self.reconcile_article(article).await?;
            self.processed_articles += 1;
        }
        self.current_article = None;
        self.phase = SyncPhase::Sweeping;
        self.publish().await?;
        let present = articles.iter().map(|article| article.id.clone()).collect();
        let deactivated = sync_store::sweep(self.source, present).await?;
        self.lists.deactivated.extend(deactivated);
        tracing::info!(
            destination = self.source.destination_id,
            listed = articles.len(),
            created = self.lists.created.len(),
            updated = self.lists.updated.len(),
            unchanged = self.lists.unchanged.len(),
            deactivated = self.lists.deactivated.len(),
            failed = self.lists.failed.len(),
            warnings = self.lists.warnings.len(),
            "synced a Spreadconnect destination"
        );

        Ok(self.report(None))
    }

    fn report(self, failure: Option<SpodError>) -> SyncReport {
        SyncReport {
            environment: Some(self.source.environment),
            status: if failure.is_none() {
                SyncStatus::Completed
            } else {
                SyncStatus::Failed
            },
            failure,
            started_at: self.started_at,
            finished_at: laravel::now().into(),
            fetched_articles: self.fetched_articles,
            lists: self.lists,
        }
    }

    /// Shows the progress to the admin.
    async fn publish(&self) -> laravel::Result<()> {
        let progress = SyncProgress {
            environment: Some(self.source.environment),
            phase: self.phase,
            started_at: self.started_at,
            fetched_articles: self.fetched_articles,
            processed_articles: self.processed_articles,
            current_article: self.current_article.clone(),
            lists: self.lists.clone(),
        };
        save(
            self.source.destination_id,
            &SyncState {
                progress: Some(progress),
                report: None,
            },
        )
        .await
    }

    /// Every article of the merchant, or the reason there is no complete list: a refusal, a page
    /// without a count, a count that moves, a repeated article id, a page that answered nothing
    /// while more were promised, or more pages than any catalog has.
    async fn list_articles(&self) -> Result<Vec<CatalogArticle>, SpodError> {
        let unreadable = |why: &str| {
            tracing::warn!(
                destination = self.source.destination_id,
                "SPOD article listing abandoned: {why}"
            );
            SpodError::ProviderAnswerUnreadable
        };
        let mut collected = Vec::new();
        let mut seen = HashSet::new();
        let mut promised = None;
        for _ in 0..MAX_PAGES {
            let page = self.api.articles(PAGE_LIMIT, collected.len()).await?;
            let Some(count) = page.count else {
                return Err(unreadable("no count"));
            };
            if promised.is_some_and(|promised| promised != count) {
                return Err(unreadable("a moving count"));
            }
            promised = Some(count);
            if !page.items.iter().all(|item| seen.insert(item.id.clone())) {
                return Err(unreadable("a repeated article id"));
            }
            let empty = page.items.is_empty();
            collected.extend(page.items);
            if collected.len() >= count {
                return Ok(collected);
            }
            if empty {
                return Err(unreadable("fewer articles than promised"));
            }
        }

        Err(unreadable("more pages than a catalog has"))
    }

    fn warn(&mut self, article: &CatalogArticle, code: SyncWarningCode, detail: String) {
        self.lists.warnings.push(SyncWarning {
            code,
            spreadconnect_article_id: Some(article.id.clone()),
            detail,
        });
    }

    /// An article the run wrote nothing for, with the reason next to it.
    fn fail(&mut self, article: &CatalogArticle, code: SyncWarningCode, detail: String) {
        self.warn(article, code, detail);
        self.lists.failed.push(SyncLine {
            spreadconnect_article_id: article.id.clone(),
            name: article.title.clone(),
            ..SyncLine::default()
        });
    }

    /// One listed article into one transaction, or into one reason it produced none: several product
    /// types, no printable variant, an id longer than its column, two colours of one name, or a
    /// calibration the partner did not answer. Each leaves a stored row exactly as it is.
    async fn reconcile_article(&mut self, article: &CatalogArticle) -> laravel::Result<()> {
        let variants = distinct_products(article.variants.iter().filter(|variant| {
            variant.product_type_id > 0
                && variant.appearance_id > 0
                && variant.size_id > 0
                && !variant.appearance_name.trim().is_empty()
        }));
        let Some(first) = variants.first() else {
            self.fail(
                article,
                SyncWarningCode::ArticleWithoutVariants,
                "No printable variant".into(),
            );
            return Ok(());
        };
        let (product_type_id, first_appearance) = (first.product_type_id, first.appearance_id);
        if variants
            .iter()
            .any(|variant| variant.product_type_id != product_type_id)
        {
            let detail = "The variants name more than one product type".into();
            self.fail(article, SyncWarningCode::MixedProductTypes, detail);
            return Ok(());
        }
        if has_unusable_id(article, &variants) {
            let detail = format!("An id of this article is longer than {SPREADCONNECT_ID_MAX} characters");
            self.fail(article, SyncWarningCode::SpodIdUnusable, detail);
            return Ok(());
        }
        let color_names: Vec<String> = appearance_ids_of(&variants)
            .into_iter()
            .map(|appearance_id| color_name_of(article, appearance_id))
            .collect();
        if color_names.iter().collect::<HashSet<_>>().len() != color_names.len() {
            let detail = "Two colours of this article share a name".into();
            self.fail(article, SyncWarningCode::ColorNameDuplicate, detail);
            return Ok(());
        }
        let calibration = self.calibrator.calibrate(product_type_id, first_appearance).await;
        if let Calibration::Unavailable(detail) = calibration {
            self.fail(article, SyncWarningCode::CalibrationUnavailable, detail);
            return Ok(());
        }

        let stored = sync_store::find_pictures(self.source, &article.id).await?;
        let expected_existing = stored.is_some();
        if self
            .write_article(
                article,
                &variants,
                product_type_id,
                &calibration,
                stored,
                expected_existing,
            )
            .await?
        {
            self.write_article(article, &variants, product_type_id, &calibration, None, false)
                .await?;
        }

        Ok(())
    }

    /// Fetches what the article needs and writes it; answers whether the write found the article
    /// gone and has to be repeated from nothing. The files this attempt minted are deleted again
    /// then; a reused file belongs to the stored row and is never deleted here.
    async fn write_article(
        &mut self,
        article: &CatalogArticle,
        variants: &[CatalogVariant],
        product_type_id: i64,
        calibration: &Calibration,
        stored: Option<StoredPictures>,
        expected_existing: bool,
    ) -> laravel::Result<bool> {
        let stored = stored.unwrap_or_default();
        let mut colors = Vec::new();
        for (position, appearance_id) in (1..).zip(appearance_ids_of(variants)) {
            colors.push(
                self.resolve_color(article, product_type_id, appearance_id, position, &stored)
                    .await?,
            );
        }
        let chart = self.size_chart_answer(product_type_id).await;
        let size_chart = self
            .size_chart(article, product_type_id, chart.as_ref(), &stored)
            .await?;
        let size_measurements = chart.as_ref().map(|chart| size_measurements_of(chart, variants));
        let prepared = self.prepare(
            article,
            variants,
            product_type_id,
            &colors,
            calibration,
            size_chart,
            size_measurements,
        );

        let Some(outcome) = sync_store::upsert(self.source, &prepared, expected_existing).await? else {
            for color in colors {
                for filename in color.minted {
                    delete_unused(SpodArticle::LISTING_IMAGE_FOLDER, filename).await;
                }
                if let Some(filename) = color.minted_mockup {
                    delete_unused(SpodArticle::MOCKUP_FOLDER, filename).await;
                }
            }
            return Ok(true);
        };
        match outcome.kind {
            WriteKind::Created => self.lists.created.push(outcome.line),
            WriteKind::Updated => self.lists.updated.push(outcome.line),
            WriteKind::Unchanged => self.lists.unchanged.push(outcome.line),
        }
        self.lists.warnings.extend(outcome.warnings);
        for filename in outcome.released_listing_images {
            delete_unused(SpodArticle::LISTING_IMAGE_FOLDER, filename).await;
        }
        for filename in outcome.released_mockups {
            delete_unused(SpodArticle::MOCKUP_FOLDER, filename).await;
        }
        if let Some(filename) = outcome.released_size_chart {
            delete_unused(SpodArticle::SIZE_CHART_FOLDER, filename).await;
        }

        Ok(false)
    }

    /// One colour and its pictures: every listing image the partner lists for it, in its order,
    /// reused when a stored image has the same partner id and its file is still there, and its
    /// mockup. An unreadable colour value becomes a neutral grey; a colour without a readable
    /// value, a stored listing image or a mockup is not for sale this run.
    async fn resolve_color(
        &mut self,
        article: &CatalogArticle,
        product_type_id: i64,
        appearance_id: i64,
        position: i32,
        stored: &StoredPictures,
    ) -> laravel::Result<ResolvedColor> {
        let color_hex = parse_color_hex(
            first_variant_of(article, appearance_id)
                .appearance_color_value
                .as_deref(),
        );
        if color_hex.is_none() {
            let detail = format!("Appearance {appearance_id} has no colour value this shop can read");
            self.warn(article, SyncWarningCode::ColorValueUnreadable, detail);
        }
        let stored_images = stored.listing_images.get(&appearance_id);
        let mut minted = Vec::new();
        let mut images = Vec::new();
        for image in article
            .images
            .iter()
            .filter(|image| image.appearance_id == Some(appearance_id))
        {
            let reused = stored_images
                .and_then(|stored| stored.iter().find(|(id, _)| id.as_deref() == Some(image.id.as_str())))
                .map(|(_, filename)| filename.clone());
            let reused = match reused {
                Some(filename) if is_stored(SpodArticle::LISTING_IMAGE_FOLDER, &filename).await => Some(filename),
                _ => None,
            };
            let filename = match reused {
                Some(filename) => Some(filename),
                None => {
                    let stored = self
                        .store_download(&image.download_url(), SpodArticle::LISTING_IMAGE_FOLDER)
                        .await;
                    minted.extend(stored.clone());
                    stored
                }
            };
            match filename {
                Some(filename) => images.push((image.id.clone(), filename)),
                None => {
                    let detail = format!("Image {} of appearance {appearance_id} could not be stored", image.id);
                    self.warn(article, SyncWarningCode::ImageDownloadFailed, detail);
                }
            }
        }
        if images.is_empty() {
            let detail = format!("Appearance {appearance_id} has no image this shop could store");
            self.warn(article, SyncWarningCode::ColorWithoutImage, detail);
        }
        let (mockup, mockup_available) = self.mockup(article, product_type_id, appearance_id, stored).await;

        Ok(ResolvedColor {
            sellable: color_hex.is_some() && !images.is_empty() && mockup_available,
            minted,
            minted_mockup: mockup.as_ref().map(|mockup| mockup.filename.clone()),
            prepared: PreparedAppearance {
                spreadconnect_appearance_id: appearance_id,
                color_name: color_name_of(article, appearance_id),
                color_hex: color_hex.unwrap_or_else(|| FALLBACK_COLOR_HEX.to_owned()),
                position,
                listing_images: (!images.is_empty()).then_some(images),
                mockup,
            },
        })
    }

    /// The blank front mockup of one colour, fetched unless the stored one came from the same URL
    /// and its file is still there. Answers the new file, if any, and whether the colour has one.
    async fn mockup(
        &mut self,
        article: &CatalogArticle,
        product_type_id: i64,
        appearance_id: i64,
        stored: &StoredPictures,
    ) -> (Option<SourcedFile>, bool) {
        let url = self
            .calibrator
            .mockup_url(product_type_id, appearance_id)
            .await
            .filter(|url| url.chars().count() <= URL_MAX);
        let Some(url) = url else {
            let detail = format!("Appearance {appearance_id} has no mockup this shop can store");
            self.warn(article, SyncWarningCode::MockupUnavailable, detail);
            return (None, false);
        };
        if let Some(mockup) = stored.mockups.get(&appearance_id)
            && mockup.url == url
            && is_stored(SpodArticle::MOCKUP_FOLDER, &mockup.filename).await
        {
            return (None, true);
        }
        match self.store_download(&url, SpodArticle::MOCKUP_FOLDER).await {
            Some(filename) => (Some(SourcedFile { url, filename }), true),
            None => {
                let detail = format!("The mockup of appearance {appearance_id} could not be stored");
                self.warn(article, SyncWarningCode::MockupUnavailable, detail);
                (None, false)
            }
        }
    }

    /// The size chart answer of the product type, asked for once per type per run.
    async fn size_chart_answer(&mut self, product_type_id: i64) -> Option<SizeChart> {
        if !self.size_charts.contains_key(&product_type_id) {
            let answer = self.api.size_chart(product_type_id).await.ok();
            self.size_charts.insert(product_type_id, answer);
        }
        self.size_charts[&product_type_id].clone()
    }

    /// The size chart picture of the product type, downloaded once per type per run, or `None`
    /// when the stored one stays (same URL and its file still there, or none could be had).
    async fn size_chart(
        &mut self,
        article: &CatalogArticle,
        product_type_id: i64,
        chart: Option<&SizeChart>,
        stored: &StoredPictures,
    ) -> laravel::Result<Option<SourcedFile>> {
        let url = chart
            .and_then(|chart| chart.size_image_url.clone())
            .filter(|url| !url.trim().is_empty() && url.chars().count() <= URL_MAX);
        let Some(url) = url else {
            let detail = format!("Product type {product_type_id} answered no size chart this shop can store");
            self.warn(article, SyncWarningCode::SizeChartUnavailable, detail);
            return Ok(None);
        };
        if let Some(chart) = &stored.size_chart
            && chart.url == url
            && is_stored(SpodArticle::SIZE_CHART_FOLDER, &chart.filename).await
        {
            return Ok(None);
        }
        if !self.size_chart_files.contains_key(&product_type_id) {
            let filename = self.store_download(&url, SpodArticle::SIZE_CHART_FOLDER).await;
            self.size_chart_files.insert(product_type_id, filename);
        }
        match self.size_chart_files[&product_type_id].clone() {
            Some(filename) => Ok(Some(SourcedFile { url, filename })),
            None => {
                let detail = format!("The size chart of product type {product_type_id} could not be stored");
                self.warn(article, SyncWarningCode::SizeChartUnavailable, detail);
                Ok(None)
            }
        }
    }

    /// The article as it will be written; a failed calibration is reported here, once per article.
    #[allow(clippy::too_many_arguments)]
    fn prepare(
        &mut self,
        article: &CatalogArticle,
        variants: &[CatalogVariant],
        product_type_id: i64,
        colors: &[ResolvedColor],
        calibration: &Calibration,
        size_chart: Option<SourcedFile>,
        size_measurements: Option<Vec<PreparedMeasurement>>,
    ) -> PreparedArticle {
        if let Calibration::Failed(detail) = calibration {
            let detail = format!("The print frame of product type {product_type_id} could not be measured ({detail})");
            self.warn(article, SyncWarningCode::CalibrationFailed, detail);
        }
        let title = article.title.trim();
        if title.chars().count() > NAME_MAX {
            self.warn(article, SyncWarningCode::TitleTruncated, "The title did not fit".into());
        }
        if article.description.chars().count() > DESCRIPTION_LONG_MAX {
            self.warn(
                article,
                SyncWarningCode::DescriptionTruncated,
                "The description did not fit".into(),
            );
        }
        let sellable: HashSet<i64> = colors
            .iter()
            .filter(|color| color.sellable)
            .map(|color| color.prepared.spreadconnect_appearance_id)
            .collect();
        let (hotspot, print_frame, print_mask) = match calibration {
            Calibration::Measured { hotspot, frame, mask } => {
                (Some(hotspot.clone()), Some(frame.print_frame()), mask.clone())
            }
            _ => (None, None, None),
        };

        PreparedArticle {
            spreadconnect_article_id: article.id.clone(),
            name: truncate(title, NAME_MAX),
            description_short: truncate(&article.description, DESCRIPTION_SHORT_MAX),
            description_long: truncate(&article.description, DESCRIPTION_LONG_MAX),
            product_type_id,
            product_type_name: truncate(variants[0].product_type_name.trim(), NAME_MAX),
            hotspot,
            print_frame,
            print_mask,
            size_chart,
            size_measurements,
            purchase_price_cents: purchase_price_of(variants),
            appearances: colors
                .iter()
                .map(|color| PreparedAppearance {
                    spreadconnect_appearance_id: color.prepared.spreadconnect_appearance_id,
                    color_name: color.prepared.color_name.clone(),
                    color_hex: color.prepared.color_hex.clone(),
                    position: color.prepared.position,
                    listing_images: color.prepared.listing_images.clone(),
                    mockup: color.prepared.mockup.clone(),
                })
                .collect(),
            variants: variants
                .iter()
                .map(|variant| PreparedVariant {
                    product_type_id: variant.product_type_id,
                    appearance_id: variant.appearance_id,
                    size_id: variant.size_id,
                    spreadconnect_variant_id: variant.id.clone(),
                    size_label: truncate(&variant.size_name, SIZE_LABEL_MAX),
                    sku: variant.sku.as_deref().map(|sku| truncate(sku, SKU_MAX)),
                    active: sellable.contains(&variant.appearance_id),
                })
                .collect(),
        }
    }

    /// Downloads `url` into `folder` of the public disk and answers the new file's name, or `None`
    /// when the partner or the storage refused.
    async fn store_download(&self, url: &str, folder: &str) -> Option<String> {
        let download = client::download(url, self.api.timeout_seconds).await.ok()?;
        match images::store(Visibility::Public, folder, download.bytes, Some(download.content_type)).await {
            Ok(filename) => Some(filename),
            Err(error) => {
                tracing::error!(
                    error = error_details(&error),
                    folder,
                    "a SPOD picture could not be stored"
                );
                None
            }
        }
    }
}

async fn is_stored(folder: &str, filename: &str) -> bool {
    example_images::is_stored(folder, filename).await.unwrap_or(false)
}

/// Deletes a picture no row names any more.
pub async fn delete_unused(folder: &'static str, filename: String) {
    example_images::delete_unused(folder, Some(filename), async |filename| {
        if folder == SpodArticle::SIZE_CHART_FOLDER {
            SpodArticle::query()
                .filter(SpodArticle::size_chart_image_filename.eq(filename))
                .exists()
                .await
        } else {
            SpodImage::query()
                .filter(SpodImage::filename.eq(filename))
                .exists()
                .await
        }
    })
    .await;
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// The variants with the first of each product triple, the key a variant is matched by.
fn distinct_products<'v>(variants: impl Iterator<Item = &'v CatalogVariant>) -> Vec<CatalogVariant> {
    let mut seen = HashSet::new();
    variants
        .filter(|variant| seen.insert((variant.product_type_id, variant.appearance_id, variant.size_id)))
        .cloned()
        .collect()
}

/// The colours of the variants in the order they first appear.
fn appearance_ids_of(variants: &[CatalogVariant]) -> Vec<i64> {
    let mut seen = HashSet::new();
    variants
        .iter()
        .map(|variant| variant.appearance_id)
        .filter(|id| seen.insert(*id))
        .collect()
}

/// The first listed variant of a colour; the colour comes from the variants, so one exists.
fn first_variant_of(article: &CatalogArticle, appearance_id: i64) -> &CatalogVariant {
    article
        .variants
        .iter()
        .find(|variant| variant.appearance_id == appearance_id)
        .expect("a colour of the variants has a variant")
}

fn color_name_of(article: &CatalogArticle, appearance_id: i64) -> String {
    truncate(
        first_variant_of(article, appearance_id).appearance_name.trim(),
        COLOR_NAME_MAX,
    )
}

/// Whether a partner id this article would be stored under is longer than its column: the
/// article's own, a variant's, or a listing image's of one of the variants' colours. Checked before
/// anything is downloaded, because the alternative is a transaction that fails halfway.
fn has_unusable_id(article: &CatalogArticle, variants: &[CatalogVariant]) -> bool {
    let too_long = |id: &str| id.chars().count() > SPREADCONNECT_ID_MAX;
    let colors: HashSet<i64> = variants.iter().map(|variant| variant.appearance_id).collect();
    too_long(&article.id)
        || variants.iter().any(|variant| too_long(&variant.id))
        || article.images.iter().any(|image| {
            too_long(&image.id)
                && image
                    .appearance_id
                    .is_some_and(|appearance| colors.contains(&appearance))
        })
}

/// The highest purchase price of the variants in cents, so the margin holds for the dearest size.
fn purchase_price_of(variants: &[CatalogVariant]) -> Option<i32> {
    variants
        .iter()
        .map(|variant| (variant.b2b_price.unwrap_or(0.0) * 100.0).round() as i64)
        .filter(|cents| *cents > 0 && *cents < PURCHASE_CENTS_LIMIT)
        .max()
        .map(|cents| cents as i32)
}

/// The measurements of the sizes the variants sell: names trimmed, values rounded to one decimal,
/// the first of a duplicate name within one size kept. An entry with an empty name, a name over its
/// column, or a value the column cannot hold above zero is dropped.
fn size_measurements_of(chart: &SizeChart, variants: &[CatalogVariant]) -> Vec<PreparedMeasurement> {
    let sold: HashSet<i64> = variants.iter().map(|variant| variant.size_id).collect();
    let mut seen = HashSet::new();
    let mut measurements = Vec::new();
    for size in chart.sizes.iter().filter(|size| sold.contains(&size.size_id)) {
        for measurement in &size.measurements {
            let name = measurement.name.trim();
            let tenths = (measurement.value_mm * 10.0).round();
            let value_mm = tenths / 10.0;
            if name.is_empty() || name.chars().count() > MEASUREMENT_NAME_MAX || seen.contains(&(size.size_id, name)) {
                continue;
            }
            if !(value_mm > 0.0 && value_mm < MEASUREMENT_MM_LIMIT) {
                continue;
            }
            seen.insert((size.size_id, name));
            measurements.push(PreparedMeasurement {
                size_id: size.size_id,
                name: name.to_owned(),
                value_mm: (Decimal::from(tenths as i64) / Decimal::from(10)).with_scale(1),
            });
        }
    }
    measurements
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::spod::client::{SizeChartMeasurement, SizeChartSize};

    fn variant(size_id: i64, b2b_price: Option<f64>) -> CatalogVariant {
        CatalogVariant {
            id: format!("v{size_id}"),
            product_type_id: 812,
            product_type_name: "T-Shirt".into(),
            appearance_id: 1,
            appearance_name: "Black".into(),
            appearance_color_value: None,
            size_id,
            size_name: "M".into(),
            sku: None,
            b2b_price,
        }
    }

    #[test]
    fn the_purchase_price_is_the_dearest_usable_one() {
        let variants = [
            variant(1, Some(9.99)),
            variant(2, Some(12.345)),
            variant(3, Some(-1.0)),
            variant(4, None),
        ];

        assert_eq!(purchase_price_of(&variants), Some(1235));
        assert_eq!(purchase_price_of(&[variant(1, Some(200_000.0))]), None);
    }

    #[test]
    fn size_measurements_are_normalised_to_their_columns() {
        let measurement = |name: &str, value_mm| SizeChartMeasurement {
            name: name.into(),
            value_mm,
        };
        let chart = SizeChart {
            size_image_url: None,
            sizes: vec![
                SizeChartSize {
                    size_id: 1,
                    name: "M".into(),
                    measurements: vec![
                        measurement(" A ", 510.04),
                        measurement("A", 999.0),
                        measurement("B", 0.0),
                        measurement("", 10.0),
                    ],
                },
                SizeChartSize {
                    size_id: 9,
                    name: "XXL".into(),
                    measurements: vec![measurement("A", 1.0)],
                },
            ],
        };

        let measurements = size_measurements_of(&chart, &[variant(1, None)]);

        assert_eq!(
            measurements,
            [PreparedMeasurement {
                size_id: 1,
                name: "A".into(),
                value_mm: "510.0".parse().unwrap()
            }]
        );
    }
}
