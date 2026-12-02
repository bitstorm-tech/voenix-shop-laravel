use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{
    Price, Prompt, PromptCategory, PromptPolicy, PromptSlot, PromptSlotVariant, PromptSubcategory, User, Vat,
};
use crate::support::pricing::{self, CalculatedPrice, PriceInput};

/// Has neither position nor price id: a new prompt goes last, and a prompt owns its price row.
#[laravel::input(fills = Prompt)]
#[validate(authorize(PromptPolicy::manage))]
pub struct PromptInput {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(required)]
    pub prompt_text: String,
    #[validate(required, label = "category")]
    pub prompt_category_id: i64,
    #[validate(label = "subcategory")]
    pub prompt_subcategory_id: Option<i64>,
    #[validate(max_length(255), label = "example image")]
    pub example_image_filename: Option<String>,
    #[validate(max_length(255), label = "LLM")]
    pub llm: Option<String>,
    pub active: bool,
    pub archived: bool,
    #[fill(skip)]
    #[serde(default)]
    #[validate(each(exists(PromptSlotVariant::id)))]
    pub prompt_slot_variant_ids: Vec<i64>,
    #[fill(skip)]
    pub price: PriceInput,
}

#[derive(Serialize)]
struct PromptRow {
    #[serde(flatten)]
    prompt: Prompt,
    price: Option<CalculatedPrice>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PromptPolicy::manage, ()).await?;

    let prompts = Prompt::query()
        .with((Prompt::prompt_category, Prompt::prompt_subcategory))
        .order_by(Prompt::position)
        .order_by(Prompt::id)
        .get()
        .await?;
    let price_ids: Vec<i64> = prompts.iter().filter_map(|prompt| prompt.price_id).collect();
    let mut prices = pricing::find(&price_ids).await?;
    let prompts: Vec<PromptRow> = prompts
        .into_iter()
        .map(|prompt| PromptRow {
            price: prompt.price_id.and_then(|id| prices.remove(&id)),
            prompt,
        })
        .collect();
    let categories = PromptCategory::query()
        .order_by(PromptCategory::position)
        .order_by(PromptCategory::id)
        .get()
        .await?;
    let subcategories = PromptSubcategory::query()
        .order_by(PromptSubcategory::position)
        .order_by(PromptSubcategory::id)
        .get()
        .await?;

    head::merge(Head::new().title("Prompts"));

    Ok(inertia::render(
        "Admin/Prompts/Index",
        props! { prompts, categories, subcategories },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PromptPolicy::manage, ()).await?;

    editor(None, None).await
}

pub async fn edit(user: Authenticated<User>, mut prompt: Prompt) -> laravel::Result<Page> {
    user.authorize(PromptPolicy::manage, ()).await?;

    prompt.load(Prompt::prompt_slot_variants).await?;
    let price = match prompt.price_id {
        Some(id) => pricing::find(&[id]).await?.remove(&id),
        None => None,
    };

    editor(Some(prompt), price).await
}

pub async fn store(Valid(mut input): Valid<PromptInput>) -> laravel::Result<Redirect> {
    ensure_example_image_is_stored(input.example_image_filename.as_deref()).await?;
    let price = pricing::prepare(input.price.clone()).await?;
    input.prompt_slot_variant_ids.sort_unstable();
    input.prompt_slot_variant_ids.dedup();

    let prompt = db::transaction(async |_| {
        lock_references(&input).await?;
        let position = Prompt::lock_order().await?.len() as i32 + 1;
        let price = create!(Price { ..&price.input }).await?;
        let prompt = create!(Prompt {
            position,
            price_id: Some(price.id),
            ..&input
        })
        .await?;
        prompt
            .prompt_slot_variants()
            .sync(&input.prompt_slot_variant_ids)
            .await?;
        Ok(prompt)
    })
    .await?;

    inertia::flash("toast", format!("{} was created.", prompt.title))?;

    Ok(redirect!(index))
}

/// Keeps the position and the id of the price row; a prompt that has no price yet gets one.
pub async fn update(mut prompt: Prompt, Valid(mut input): Valid<PromptInput>) -> laravel::Result<Redirect> {
    ensure_example_image_is_stored(input.example_image_filename.as_deref()).await?;
    let price = pricing::prepare(input.price.clone()).await?;
    input.prompt_slot_variant_ids.sort_unstable();
    input.prompt_slot_variant_ids.dedup();

    let replaced_image = db::transaction(async |_| {
        lock_references(&input).await?;
        prompt.refresh().await?;
        let replaced_image = prompt.example_image_filename.clone();
        let price_id = match prompt.price_id {
            Some(id) => {
                let mut stored = Price::find_or_fail(id).await?;
                update!(stored { ..&price.input }).await?;
                id
            }
            None => create!(Price { ..&price.input }).await?.id,
        };
        update!(prompt {
            price_id: Some(price_id),
            ..&input
        })
        .await?;
        prompt
            .prompt_slot_variants()
            .sync(&input.prompt_slot_variant_ids)
            .await?;
        Ok(replaced_image)
    })
    .await?;
    delete_unused_example_image(replaced_image).await;

    inertia::flash("toast", format!("{} was saved.", prompt.title))?;

    Ok(redirect!(index))
}

async fn editor(prompt: Option<Prompt>, price: Option<CalculatedPrice>) -> laravel::Result<Page> {
    let categories = PromptCategory::query()
        .order_by(PromptCategory::position)
        .order_by(PromptCategory::id)
        .get()
        .await?;
    let subcategories = PromptSubcategory::query()
        .order_by(PromptSubcategory::position)
        .order_by(PromptSubcategory::id)
        .get()
        .await?;
    let slots = PromptSlot::query()
        .order_by(PromptSlot::position)
        .order_by(PromptSlot::id)
        .get()
        .await?;
    let variants = PromptSlotVariant::query()
        .order_by(PromptSlotVariant::name)
        .order_by(PromptSlotVariant::id)
        .get()
        .await?;
    let vats = Vat::query().order_by(Vat::id).get().await?;
    let default_price = pricing::default_price().await?;

    head::merge(Head::new().title(prompt.as_ref().map_or("New Prompt", |_| "Edit Prompt")));

    Ok(inertia::render(
        "Admin/Prompts/Edit",
        props! { prompt, price, default_price, categories, subcategories, slots, variants, vats },
    ))
}

/// Holds every category lock until the transaction ends, so the subcategory stays in its category.
async fn lock_references(input: &PromptInput) -> laravel::Result<()> {
    if !PromptCategory::lock_all().await?.contains(&input.prompt_category_id) {
        invalid!(prompt_category_id => "The selected category does not exist.");
    }
    let Some(subcategory_id) = input.prompt_subcategory_id else {
        return Ok(());
    };
    let is_in_category = PromptSubcategory::query()
        .filter(
            PromptSubcategory::id.eq(subcategory_id)
                & PromptSubcategory::prompt_category_id.eq(input.prompt_category_id),
        )
        .exists()
        .await?;
    if !is_in_category {
        invalid!(prompt_subcategory_id => "The selected subcategory does not belong to the category.");
    }

    Ok(())
}

/// The name must be one the example image upload answered; no prompt may point outside its folder.
async fn ensure_example_image_is_stored(filename: Option<&str>) -> laravel::Result<()> {
    let Some(filename) = filename else {
        return Ok(());
    };
    let is_stored = !filename.contains('/')
        && !filename.starts_with('.')
        && storage::disk("public")?
            .exists(&Prompt::example_image_path(filename))
            .await?;
    if !is_stored {
        invalid!(example_image_filename => "The example image does not exist.");
    }

    Ok(())
}

// An orphaned file harms nobody, so a failed delete is only logged...
async fn delete_unused_example_image(filename: Option<String>) {
    let Some(filename) = filename else {
        return;
    };
    let result: laravel::Result<()> = async {
        let is_used = Prompt::query()
            .filter(Prompt::example_image_filename.eq(&filename))
            .exists()
            .await?;
        if !is_used {
            storage::disk("public")?
                .delete(&Prompt::example_image_path(&filename))
                .await?;
        }
        Ok(())
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, filename, "could not delete an unused prompt example image");
    }
}
