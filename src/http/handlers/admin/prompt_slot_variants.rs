use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::prompt_slots;
use crate::models::{PromptSlot, PromptSlotPolicy, PromptSlotVariant, User};
use crate::support::constraints;

#[laravel::input(fills = PromptSlotVariant)]
#[validate(authorize(PromptSlotPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct NewPromptSlotVariant {
    #[validate(required, exists(PromptSlot::id), label = "slot")]
    pub prompt_slot_id: i64,
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
    #[validate(required, max_length(10000))]
    #[schemars(length(min = 1, max = 10000))]
    pub prompt: String,
    #[validate(max_length(1000))]
    #[schemars(length(max = 1000))]
    pub description: Option<String>,
}

/// Has no slot: a variant never changes its slot.
#[laravel::input(fills = PromptSlotVariant)]
#[validate(authorize(PromptSlotPolicy::manage))]
#[derive(schemars::JsonSchema)]
pub struct PromptSlotVariantInput {
    #[validate(required, max_length(255))]
    #[schemars(length(min = 1, max = 255))]
    pub name: String,
    #[validate(required, max_length(10000))]
    #[schemars(length(min = 1, max = 10000))]
    pub prompt: String,
    #[validate(max_length(1000))]
    #[schemars(length(max = 1000))]
    pub description: Option<String>,
}

pub async fn store(Valid(input): Valid<NewPromptSlotVariant>) -> laravel::Result<Redirect> {
    let variant = or_taken(create!(PromptSlotVariant { ..input }).await)?;

    inertia::flash("toast", format!("{} was created.", variant.name))?;

    Ok(redirect!(prompt_slots::index))
}

pub async fn update(
    mut variant: PromptSlotVariant,
    Valid(input): Valid<PromptSlotVariantInput>,
) -> laravel::Result<Redirect> {
    or_taken(update!(variant { ..input }).await)?;

    inertia::flash("toast", format!("{} was saved.", variant.name))?;

    Ok(redirect!(prompt_slots::index))
}

pub async fn destroy(user: Authenticated<User>, variant: PromptSlotVariant) -> laravel::Result<Redirect> {
    user.authorize(PromptSlotPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", variant.name);
    match variant.delete().await {
        Err(error) if constraints::is_foreign_key_violation(&error) => {
            invalid!(prompt_slot_variant => "This prompt slot variant is used by prompts and cannot be deleted.")
        }
        result => result?,
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(prompt_slots::index))
}

// Variant names are unique across all slots.
fn or_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "A prompt slot variant with this name already exists.")
        }
        result => result,
    }
}
