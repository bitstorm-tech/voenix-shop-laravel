use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::auth::policy;
use laravel::model::{BelongsTo, create, model, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

const PREFIX: &str = "vnx_";

/// A named credential with which an AI client acts as the admin who created it, on the admin routes
/// that open for a token. It has no expiry: deleting it revokes it.
#[model]
pub struct AccessToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub created_at: Timestamp,
    pub last_used_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl AccessToken {
    /// Stores a new token for `user` and answers it with its plain value, which exists only here.
    pub async fn issue(user: &User, name: &str) -> laravel::Result<(Self, String)> {
        let plain = format!("{PREFIX}{}", str::random(43));
        let token = create!(AccessToken {
            user_id: user.id,
            name,
            token_hash: hash(&plain),
        })
        .await?;

        Ok((token, plain))
    }

    /// The token with this plain value, or `None` for an unknown, revoked or malformed one.
    pub async fn find_by_plain(plain: &str) -> laravel::Result<Option<Self>> {
        if !plain.starts_with(PREFIX) {
            return Ok(None);
        }

        Self::first_where(Self::token_hash.eq(hash(plain))).await
    }

    /// Stamps the use at most once a minute: an MCP call presents the token twice, to the endpoint
    /// and to the admin route it calls.
    pub async fn mark_used(&self) -> laravel::Result<()> {
        let a_minute_ago = laravel::now().minus(1.minutes()).timestamp();
        let stale = Self::last_used_at.is_null() | Self::last_used_at.lt(a_minute_ago);
        update!(Self::query().filter(Self::id.eq(self.id) & stale) { last_used_at: laravel::now() }).await?;

        Ok(())
    }
}

fn hash(plain: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(plain))
}

pub struct AccessTokenPolicy;

#[policy]
impl AccessTokenPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}
