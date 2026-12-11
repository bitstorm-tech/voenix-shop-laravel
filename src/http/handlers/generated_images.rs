use laravel::auth::Auth;
use laravel::errors::Status;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::models::{MagicCoinBalance, MagicCoinOwner, Mug, PrintAspectRatio, Prompt, SpodArticle, User};
use crate::rules;
use crate::support::catalog::ArticleType;
use crate::support::fal::{self, Image};
use crate::support::guest::GuestToken;
use crate::support::logging::error_details;

/// A customer's photo, the chosen style, and the article whose print shape the design takes.
#[laravel::input]
#[validate(anyone)]
pub struct Generation {
    #[validate(required, rules::Image)]
    pub image: UploadedFile,
    pub prompt_id: i64,
    pub article_type: ArticleType,
    pub article_id: i64,
}

#[derive(Debug, thiserror::Error, Status)]
pub enum GenerationRefused {
    /// The storefront opens its out-of-coins dialog on this status.
    #[error("Not enough Magic Coins.")]
    #[status(402)]
    InsufficientCoins,
    #[error("The article does not exist.")]
    #[status(404)]
    UnknownArticle,
    #[error("The prompt does not exist.")]
    #[status(404)]
    UnknownPrompt,
}

/// Generates one design and answers its bytes; nothing is stored. The coin is deducted before the
/// paid provider call, so concurrent requests can never spend more than the balance, and it is
/// given back when the provider delivers nothing. A visitor without coins, an unknown article and
/// an unknown prompt are all refused before anything is spent.
pub async fn store(auth: Auth<User>, input: ValidRequest<Generation>) -> laravel::Result<Response> {
    let (input, request) = input.into_parts();
    let guest = GuestToken::of(&request);
    let owner = match auth.id().await? {
        Some(user_id) => MagicCoinOwner::User(user_id),
        None => MagicCoinOwner::Guest(guest.value.clone()),
    };

    if MagicCoinBalance::of(&owner).await? < MagicCoinBalance::GENERATION_COST {
        return Err(GenerationRefused::InsufficientCoins.into());
    }
    let aspect_ratio = print_aspect_ratio(input.article_type, input.article_id)
        .await?
        .ok_or(GenerationRefused::UnknownArticle)?;
    let (prompt, model) = Prompt::generation_prompt(input.prompt_id)
        .await?
        .ok_or(GenerationRefused::UnknownPrompt)?;
    let bytes = input.image.bytes().await?.to_vec();
    let image = Image {
        content_type: fal::image_content_type(&bytes).unwrap_or("image/jpeg"),
        bytes,
    };

    if !MagicCoinBalance::spend(&owner).await? {
        return Err(GenerationRefused::InsufficientCoins.into());
    }
    let response = match fal::generate(&image, &prompt, aspect_ratio, model).await {
        Some(generated) => Response::new(generated.bytes)
            .with_headers([("content-type", generated.content_type), ("cache-control", "no-store")]),
        None => {
            if let Err(error) = MagicCoinBalance::refund(&owner).await {
                tracing::error!(
                    error = error_details(&error),
                    "a Magic Coin could not be refunded after a failed generation"
                );
            }
            // The spend opened a balance row for this guest, so a failure hands out the cookie too.
            laravel::abort_with(502, "The image could not be generated.").into_response()
        }
    };

    Ok(match owner {
        MagicCoinOwner::Guest(_) => guest.remember(response),
        MagicCoinOwner::User(_) => response,
    })
}

/// A mug prints in its own shape, a SPOD article on a square front.
async fn print_aspect_ratio(article_type: ArticleType, id: i64) -> laravel::Result<Option<PrintAspectRatio>> {
    match article_type {
        ArticleType::Mug => Mug::query().filter(Mug::id.eq(id)).value(Mug::print_aspect_ratio).await,
        ArticleType::Spod => Ok(SpodArticle::query()
            .filter(SpodArticle::id.eq(id))
            .exists()
            .await?
            .then_some(PrintAspectRatio::Square)),
    }
}
