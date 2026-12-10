use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{AccessToken, AccessTokenPolicy, User};

#[laravel::input]
#[validate(authorize(AccessTokenPolicy::manage))]
pub struct AccessTokenInput {
    #[validate(required, max_length(100))]
    pub name: String,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(AccessTokenPolicy::manage, ()).await?;

    page(None).await
}

/// Answers the page itself rather than a redirect, so the plain token never passes through the
/// session: it is shown this once.
pub async fn store(user: Authenticated<User>, Valid(input): Valid<AccessTokenInput>) -> laravel::Result<Page> {
    let (token, plain) = AccessToken::issue(&user, &input.name).await?;

    page(Some(json!({ "name": token.name, "token": plain }))).await
}

pub async fn destroy(user: Authenticated<User>, access_token: AccessToken) -> laravel::Result<Redirect> {
    user.authorize(AccessTokenPolicy::manage, ()).await?;

    let toast = format!("{} was revoked.", access_token.name);
    access_token.delete().await?;
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}

async fn page(created: Option<Value>) -> laravel::Result<Page> {
    let tokens: Vec<Value> = AccessToken::query()
        .with(AccessToken::user)
        .order_by(AccessToken::created_at.desc())
        .order_by(AccessToken::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|token| {
            json!({
                "id": token.id,
                "name": token.name,
                "user_email": token.user.email,
                "created_at": token.created_at,
                "last_used_at": token.last_used_at,
            })
        })
        .collect();

    head::merge(Head::new().title("Access tokens"));

    Ok(inertia::render("Admin/AccessTokens/Index", props! { tokens, created }))
}
