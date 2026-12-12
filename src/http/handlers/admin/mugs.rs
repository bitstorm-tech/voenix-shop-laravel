use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, invalid};
use serde::Serialize;

use super::filtered_list;
use crate::models::{
    ArticleCategory, ArticleSubcategory, Mug, MugPolicy, MugVariant, Price, PrintAspectRatio, Supplier, User, Vat,
};
use crate::support::example_images;
use crate::support::pricing::{self, CalculatedPrice, PriceInput};

/// Has neither position nor price id: a new mug goes last, and a mug owns its price row. An omitted
/// price keeps the stored one.
#[laravel::input(fills = Mug)]
#[validate(authorize(MugPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct MugInput {
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
    #[validate(required, max_length(1000), label = "short description")]
    #[schemars(length(min = 1, max = 1000))]
    pub description_short: String,
    #[validate(required, max_length(5000), label = "long description")]
    #[schemars(length(min = 1, max = 5000))]
    pub description_long: String,
    #[serde(default)]
    pub active: bool,
    #[validate(
        required_if_accepted(active).message("An active mug requires a category."),
        required_with(article_subcategory_id),
        label = "category"
    )]
    pub article_category_id: Option<i64>,
    #[validate(label = "subcategory")]
    pub article_subcategory_id: Option<i64>,
    #[validate(exists(Supplier::id), label = "supplier")]
    pub supplier_id: Option<i64>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub supplier_article_name: Option<String>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub supplier_article_number: Option<String>,
    #[serde(default)]
    pub print_aspect_ratio: PrintAspectRatio,
    #[validate(min_value(1), label = "height")]
    #[schemars(range(min = 1))]
    pub height_mm: Option<i32>,
    #[validate(min_value(1), label = "diameter")]
    #[schemars(range(min = 1))]
    pub diameter_mm: Option<i32>,
    #[validate(min_value(1), label = "print template width")]
    #[schemars(range(min = 1))]
    pub print_template_width_mm: Option<i32>,
    #[validate(min_value(1), label = "print template height")]
    #[schemars(range(min = 1))]
    pub print_template_height_mm: Option<i32>,
    #[validate(max_length(255))]
    #[schemars(length(max = 255))]
    pub filling_quantity: Option<String>,
    /// Defaults to false when mug dimensions are provided.
    pub dishwasher_safe: Option<bool>,
    #[validate(min_value(1), label = "document format width")]
    #[schemars(range(min = 1))]
    pub document_format_width_mm: Option<i32>,
    #[validate(min_value(1), label = "document format height")]
    #[schemars(range(min = 1))]
    pub document_format_height_mm: Option<i32>,
    #[validate(min_value(0), label = "document format bottom margin")]
    #[schemars(range(min = 0))]
    pub document_format_margin_bottom_mm: Option<i32>,
    /// Replaces all variants. Include the IDs of all variants to keep and mark exactly one as default in a nonempty list.
    #[fill(skip)]
    #[serde(default)]
    pub mug_variants: Vec<MugVariantInput>,
    #[fill(skip)]
    pub price: Option<PriceInput>,
}

impl MugInput {
    /// The source defaults the flag inside its details object, so only beside another detail.
    fn default_dishwasher_safe(&mut self) {
        let has_details = self.height_mm.is_some()
            || self.diameter_mm.is_some()
            || self.print_template_width_mm.is_some()
            || self.print_template_height_mm.is_some()
            || self.filling_quantity.is_some()
            || self.document_format_width_mm.is_some()
            || self.document_format_height_mm.is_some()
            || self.document_format_margin_bottom_mm.is_some();
        if has_details {
            self.dishwasher_safe.get_or_insert(false);
        }
    }
}

/// The variant list is the complete intended state: an id updates that variant, no id adds one,
/// and a stored variant the list leaves out is deleted.
#[laravel::input(fills = MugVariant)]
#[derive(schemars::JsonSchema)]
pub struct MugVariantInput {
    #[fill(skip)]
    pub id: Option<i64>,
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
    #[validate(required, max_length(255), label = "inside color")]
    #[schemars(length(min = 1, max = 255))]
    pub inside_color_code: String,
    #[validate(required, max_length(255), label = "outside color")]
    #[schemars(length(min = 1, max = 255))]
    pub outside_color_code: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub active: bool,
    #[validate(max_length(255), label = "example image")]
    #[schemars(length(max = 255))]
    pub example_image_filename: Option<String>,
}

#[derive(Serialize)]
struct MugRow {
    #[serde(flatten)]
    mug: Mug,
    price: Option<CalculatedPrice>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(MugPolicy::manage, ()).await?;

    let mugs = Mug::query()
        .with((
            Mug::article_category,
            Mug::article_subcategory,
            Mug::supplier,
            Mug::mug_variants.query(|variants| {
                variants
                    .order_by(MugVariant::is_default.desc())
                    .order_by(MugVariant::id)
            }),
        ))
        .order_by(Mug::position)
        .order_by(Mug::id)
        .get()
        .await?;
    let price_ids: Vec<i64> = mugs.iter().filter_map(|mug| mug.price_id).collect();
    let mut prices = pricing::find(&price_ids).await?;
    let mugs: Vec<MugRow> = mugs
        .into_iter()
        .map(|mug| MugRow {
            price: mug.price_id.and_then(|id| prices.remove(&id)),
            mug,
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

    head::merge(Head::new().title("Mugs"));

    Ok(inertia::render(
        "Admin/Mugs/Index",
        props! { mugs, categories, subcategories },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(MugPolicy::manage, ()).await?;

    editor(None, None).await
}

pub async fn edit(user: Authenticated<User>, mut mug: Mug) -> laravel::Result<Page> {
    user.authorize(MugPolicy::manage, ()).await?;

    mug.load(Mug::mug_variants.query(|variants| {
        variants
            .order_by(MugVariant::is_default.desc())
            .order_by(MugVariant::name)
            .order_by(MugVariant::id)
    }))
    .await?;
    let price = match mug.price_id {
        Some(id) => pricing::find(&[id]).await?.remove(&id),
        None => None,
    };

    editor(Some(mug), price).await
}

pub async fn store(input: ValidRequest<MugInput>) -> laravel::Result<Redirect> {
    let (mut input, request) = input.into_parts();
    input.default_dishwasher_safe();
    ensure_complete(&input, None).await?;
    let price = prepare_price(&input).await?;

    let mug = db::transaction(async |_| {
        lock_references(&input).await?;
        let position = Mug::lock_order().await?.len() as i32 + 1;
        let price_id = match &price {
            Some(price) => Some(create!(Price { ..&price.input }).await?.id),
            None => None,
        };
        let mug = create!(Mug {
            position,
            price_id,
            ..&input
        })
        .await?;
        for variant in &input.mug_variants {
            create!(MugVariant {
                mug_id: mug.id,
                ..variant
            })
            .await?;
        }
        Ok(mug)
    })
    .await?;

    inertia::flash("toast", format!("{} was created.", mug.name))?;

    Ok(filtered_list(route!(index)?, &request))
}

/// Keeps the position and the id of the price row; a mug that has no price yet gets one.
pub async fn update(mut mug: Mug, input: ValidRequest<MugInput>) -> laravel::Result<Redirect> {
    let (mut input, request) = input.into_parts();
    input.default_dishwasher_safe();
    ensure_complete(&input, mug.price_id).await?;
    let price = prepare_price(&input).await?;

    let released_images = db::transaction(async |_| {
        lock_references(&input).await?;
        mug.refresh().await?;
        let price_id = match (mug.price_id, &price) {
            (price_id, None) => price_id,
            (Some(id), Some(price)) => {
                let mut stored = Price::find_or_fail(id).await?;
                update!(stored { ..&price.input }).await?;
                Some(id)
            }
            (None, Some(price)) => Some(create!(Price { ..&price.input }).await?.id),
        };
        update!(mug { price_id, ..&input }).await?;
        sync_variants(&mug, &input.mug_variants).await
    })
    .await?;
    for filename in released_images {
        delete_unused_example_image(filename).await;
    }

    inertia::flash("toast", format!("{} was saved.", mug.name))?;

    Ok(filtered_list(route!(index)?, &request))
}

pub async fn destroy(user: Authenticated<User>, mug: Mug, request: Request) -> laravel::Result<Redirect> {
    user.authorize(MugPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", mug.name);
    let released_images = db::transaction(async |_| {
        let mut ids = Mug::lock_order().await?;
        let Some(mug) = mug.fresh().await? else {
            return Ok(Vec::new());
        };
        let images = MugVariant::query()
            .filter(MugVariant::mug_id.eq(mug.id))
            .pluck(MugVariant::example_image_filename)
            .await?;
        ids.retain(|&id| id != mug.id);
        let price_id = mug.price_id;
        mug.delete().await?;
        if let Some(price_id) = price_id {
            Price::query().filter(Price::id.eq(price_id)).delete().await?;
        }
        Mug::arrange(ids).await?;
        Ok(images)
    })
    .await?;
    for filename in released_images {
        delete_unused_example_image(filename).await;
    }
    inertia::flash("toast", toast)?;

    Ok(filtered_list(route!(index)?, &request))
}

async fn editor(mug: Option<Mug>, price: Option<CalculatedPrice>) -> laravel::Result<Page> {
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
    let suppliers = Supplier::query()
        .order_by(Supplier::name)
        .order_by(Supplier::id)
        .get()
        .await?;
    let vats = Vat::query().order_by(Vat::id).get().await?;
    let default_price = pricing::default_price().await?;

    head::merge(Head::new().title(mug.as_ref().map_or("New Mug", |_| "Edit Mug")));

    Ok(inertia::render(
        "Admin/Mugs/Edit",
        props! { mug, price, default_price, categories, subcategories, suppliers, vats },
    ))
}

/// The rules over several fields, all reported at once. `stored_price_id` is the price the mug
/// keeps when the input names none.
async fn ensure_complete(input: &MugInput, stored_price_id: Option<i64>) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    let details = [
        ("height_mm", input.height_mm.is_some()),
        ("diameter_mm", input.diameter_mm.is_some()),
        ("print_template_width_mm", input.print_template_width_mm.is_some()),
        ("print_template_height_mm", input.print_template_height_mm.is_some()),
        ("dishwasher_safe", input.dishwasher_safe.is_some()),
        ("document_format_width_mm", input.document_format_width_mm.is_some()),
        ("document_format_height_mm", input.document_format_height_mm.is_some()),
        (
            "document_format_margin_bottom_mm",
            input.document_format_margin_bottom_mm.is_some(),
        ),
    ];
    let has_details = input.filling_quantity.is_some() || details.iter().any(|&(_, given)| given);
    if has_details || input.active {
        for (field, _) in details.iter().filter(|&&(_, given)| !given) {
            errors.add(*field, "Complete mug details need this value.");
        }
    }

    let variants = &input.mug_variants;
    if !variants.is_empty() && variants.iter().filter(|variant| variant.is_default).count() != 1 {
        errors.add("mug_variants", "Exactly one variant must be the default.");
    }
    let mut ids: Vec<i64> = variants.iter().filter_map(|variant| variant.id).collect();
    ids.sort_unstable();
    if ids.windows(2).any(|pair| pair[0] == pair[1]) {
        errors.add("mug_variants", "Each variant may appear only once.");
    }
    if input.active && !variants.iter().any(|variant| variant.active) {
        errors.add("mug_variants", "An active mug requires at least one active variant.");
    }
    for (index, variant) in variants.iter().enumerate() {
        if let Some(filename) = &variant.example_image_filename
            && !example_images::is_stored(MugVariant::EXAMPLE_IMAGE_FOLDER, filename).await?
        {
            errors.add(
                format!("mug_variants.{index}.example_image_filename"),
                "The example image does not exist.",
            );
        }
    }

    if input.active && input.price.is_none() && stored_price_id.is_none() {
        errors.add("price", "An active mug requires a price.");
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(())
}

async fn prepare_price(input: &MugInput) -> laravel::Result<Option<CalculatedPrice>> {
    match &input.price {
        Some(price) => Ok(Some(pricing::prepare(price.clone()).await?)),
        None => Ok(None),
    }
}

/// Holds every category lock until the transaction ends, so the subcategory stays in its category.
async fn lock_references(input: &MugInput) -> laravel::Result<()> {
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

/// Writes the submitted variant list over the stored one and answers the example images that no
/// longer belong to the variant that had them.
async fn sync_variants(mug: &Mug, submitted: &[MugVariantInput]) -> laravel::Result<Vec<Option<String>>> {
    let stored = MugVariant::query().filter(MugVariant::mug_id.eq(mug.id)).get().await?;
    let is_stored = |id| stored.iter().any(|variant: &MugVariant| variant.id == id);
    if submitted
        .iter()
        .filter_map(|variant| variant.id)
        .any(|id| !is_stored(id))
    {
        invalid!(mug_variants => "One or more variants do not belong to this mug.");
    }

    // With every default cleared first, a swap of the default never meets the one-default index...
    update!(MugVariant::query().filter(MugVariant::mug_id.eq(mug.id)) { is_default: false }).await?;
    let mut released_images = Vec::new();
    for mut variant in stored {
        match submitted.iter().find(|input| input.id == Some(variant.id)) {
            Some(input) => {
                if variant.example_image_filename != input.example_image_filename {
                    released_images.push(variant.example_image_filename.clone());
                }
                update!(variant { ..input }).await?;
            }
            None => {
                released_images.push(variant.example_image_filename.clone());
                variant.delete().await?;
            }
        }
    }
    for input in submitted.iter().filter(|input| input.id.is_none()) {
        create!(MugVariant {
            mug_id: mug.id,
            ..input
        })
        .await?;
    }

    Ok(released_images)
}

async fn delete_unused_example_image(filename: Option<String>) {
    example_images::delete_unused(MugVariant::EXAMPLE_IMAGE_FOLDER, filename, async |filename| {
        MugVariant::query()
            .filter(MugVariant::example_image_filename.eq(filename))
            .exists()
            .await
    })
    .await;
}
