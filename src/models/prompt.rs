use laravel::auth::policy;
use laravel::model::{BelongsTo, BelongsToMany, Faker, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{PromptCategory, PromptSlotVariant, PromptSubcategory, User};

/// The fal.ai model a prompt generates its images with, by its fal model id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
pub enum ImageModel {
    #[default]
    #[serde(rename = "fal-ai/nano-banana-2/edit")]
    NanoBanana,
    #[serde(rename = "openai/gpt-image-2.6/sunburst/edit")]
    GptImage,
}

/// A style a customer picks in the storefront: its text, together with the texts of its slot
/// variants, is what an image is generated from. Prompts are shown by `position`, which runs 1..n;
/// a new prompt goes last and prompts are never deleted.
#[model]
pub struct Prompt {
    pub id: i64,
    pub position: i32,
    pub title: String,
    pub prompt_text: String,
    pub prompt_category_id: i64,
    pub prompt_subcategory_id: Option<i64>,
    pub example_image_filename: Option<String>,
    pub price_id: Option<i64>,
    #[default]
    pub llm: ImageModel,
    pub active: bool,
    pub archived: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub prompt_category: BelongsTo<PromptCategory>,
    #[belongs_to]
    pub prompt_subcategory: BelongsTo<Option<PromptSubcategory>>,
    #[belongs_to_many]
    pub prompt_slot_variants: BelongsToMany<PromptSlotVariant>,
}

impl Prompt {
    /// The folder of the public disk the example images are stored in.
    pub const EXAMPLE_IMAGE_FOLDER: &str = "prompt-example-images";

    /// Locks every prompt until the transaction ends and answers their ids in display order.
    pub async fn lock_order() -> laravel::Result<Vec<i64>> {
        Prompt::query()
            .order_by(Prompt::position)
            .order_by(Prompt::id)
            .lock_for_update()
            .pluck(Prompt::id)
            .await
    }

    /// Numbers the prompts 1..n in the order of `ids`.
    pub async fn arrange(ids: Vec<i64>) -> laravel::Result<()> {
        for (position, id) in (1..).zip(ids) {
            update!(Prompt::query().filter(Prompt::id.eq(id) & Prompt::position.ne(position)) {
                position,
            })
            .await?;
        }

        Ok(())
    }

    pub fn example_image_path(filename: &str) -> String {
        format!("{}/{filename}", Self::EXAMPLE_IMAGE_FOLDER)
    }

    /// What an image is generated from: the prompt's model and its text, the prompt's own text, then
    /// the text of each slot variant in slot order, every part trimmed, blank ones dropped,
    /// separated by a blank line. `None` when the prompt is unknown, inactive, archived, or has no
    /// text of its own.
    pub async fn generation_prompt(id: i64) -> laravel::Result<Option<(String, ImageModel)>> {
        let prompt = Self::first_where(Self::id.eq(id) & Self::active.eq(true) & Self::archived.eq(false)).await?;
        let Some(prompt) = prompt.filter(|prompt| !prompt.prompt_text.trim().is_empty()) else {
            return Ok(None);
        };
        let mut variants = (*prompt.prompt_slot_variants())
            .clone()
            .with(PromptSlotVariant::prompt_slot)
            .get()
            .await?;
        variants.sort_by(|a, b| {
            (a.prompt_slot.position, a.prompt_slot_id, &a.name, a.id).cmp(&(
                b.prompt_slot.position,
                b.prompt_slot_id,
                &b.name,
                b.id,
            ))
        });

        let parts = std::iter::once(prompt.prompt_text.as_str())
            .chain(variants.iter().map(|variant| variant.prompt.as_str()))
            .map(str::trim)
            .filter(|part| !part.is_empty());

        Ok(Some((parts.collect::<Vec<_>>().join("\n\n"), prompt.llm)))
    }
}

pub struct PromptPolicy;

#[policy]
impl PromptPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Prompt)]
pub struct PromptFactory;

impl PromptFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Prompt> {
        create!(Prompt {
            position: 1,
            title: fake.sentence(),
            prompt_text: fake.sentence(),
            prompt_category: PromptCategory::factory(),
            active: true,
            archived: false,
        })
    }
}
