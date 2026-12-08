//! The shop's privacy and cookie policy, written and kept in iubenda. The server reads them, not
//! the browser: iubenda's embed script would hand every visitor's IP to iubenda before they have
//! read a word about it.

use std::sync::LazyLock;

use laravel::cache;
use laravel::http::client::{Client, reqwest};
use laravel::prelude::*;
use laravel::task;
use serde::{Deserialize, Serialize};

/// The iubenda site of the shop; its API is public, no key.
const PRIVACY_POLICY_URL: &str = "https://www.iubenda.com/api/privacy-policy/48736531/no-markup";
const COOKIE_POLICY_URL: &str = "https://www.iubenda.com/api/privacy-policy/48736531/cookie-policy/no-markup";

static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new()
        .timeout(10.seconds())
        .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
});

#[derive(Serialize, Deserialize)]
pub struct PrivacyDocuments {
    pub privacy_policy: String,
    pub cookie_policy: String,
}

/// A copy older than an hour is served while a fresh one loads in the background, and a failed
/// refresh keeps it, so an iubenda outage only shows while there is no copy at all.
pub async fn privacy_documents() -> laravel::Result<PrivacyDocuments> {
    cache::flexible("iubenda:privacy-documents", 1.hour(), 30.days(), async || {
        let (privacy_policy, cookie_policy) = task::try_join!(policy(PRIVACY_POLICY_URL), policy(COOKIE_POLICY_URL),)?;

        Ok(PrivacyDocuments {
            privacy_policy,
            cookie_policy,
        })
    })
    .await
}

async fn policy(url: &str) -> laravel::Result<String> {
    #[derive(Deserialize)]
    struct Answer {
        success: bool,
        content: String,
    }

    let answer: Answer = CLIENT.get(url).ensure_successful().await?.json()?;
    if !answer.success || answer.content.is_empty() {
        return Err(laravel::Error::msg("iubenda answered without the policy"));
    }

    Ok(answer.content)
}
