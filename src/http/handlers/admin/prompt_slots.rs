use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{PromptSlot, PromptSlotPolicy, PromptSlotVariant, User};
use crate::support::constraints;

#[laravel::input(fills = PromptSlot)]
#[validate(authorize(PromptSlotPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PromptSlotInput {
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(PromptSlotPolicy::manage, ()).await?;

    let slots = PromptSlot::query()
        .order_by(PromptSlot::position)
        .order_by(PromptSlot::id)
        .get()
        .await?;
    let variants = PromptSlotVariant::query()
        .with_count(PromptSlotVariant::prompts)
        .order_by(PromptSlotVariant::name)
        .order_by(PromptSlotVariant::id)
        .get()
        .await?;

    head::merge(Head::new().title("Prompt Slots"));

    Ok(inertia::render("Admin/PromptSlots/Index", props! { slots, variants }))
}

pub async fn store(Valid(input): Valid<PromptSlotInput>) -> laravel::Result<Redirect> {
    let slot = or_taken(
        db::transaction(async |_| {
            let position = PromptSlot::lock_next_position().await?;
            create!(PromptSlot { position, ..input }).await
        })
        .await,
    )?;

    inertia::flash("toast", format!("{} was created.", slot.name))?;

    Ok(redirect!(index))
}

pub async fn update(mut slot: PromptSlot, Valid(input): Valid<PromptSlotInput>) -> laravel::Result<Redirect> {
    or_taken(update!(slot { ..input }).await)?;

    inertia::flash("toast", format!("{} was saved.", slot.name))?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, slot: PromptSlot) -> laravel::Result<Redirect> {
    user.authorize(PromptSlotPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", slot.name);
    match slot.delete().await {
        Err(error) if constraints::is_foreign_key_violation(&error) => {
            invalid!(prompt_slot => "This prompt slot still has variants and cannot be deleted.")
        }
        result => result?,
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}

fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "A prompt slot with this name already exists.")
        }
        result => result,
    }
}
