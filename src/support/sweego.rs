use std::sync::LazyLock;

use laravel::http::client::{Client, reqwest};
use laravel::mail::{Address, Email, SentMessage, Transport, TransportOption};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SEND_URL: &str = "https://api.sweego.io/send";
const TIMEOUT_SECONDS: i64 = 30;

// Following a redirect would replay the mail and the API key to a URL this client never chose.
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new().configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
});

/// Sweego's `campaign-id`, which groups a mail's attempts in Sweego's logs.
#[derive(Serialize, Deserialize)]
pub struct SweegoCampaign(pub String);

impl TransportOption for SweegoCampaign {
    const NAME: &'static str = "sweego.campaign_id";
}

/// Delivers mail through Sweego's transactional API.
pub struct SweegoTransport {
    pub api_key: String,
}

impl Transport for SweegoTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let mut body = json!({
            "channel": "email",
            "provider": "sweego",
            "recipients": email.to().iter().map(recipient).collect::<Vec<_>>(),
            "from": recipient(email.from()),
            "subject": email.subject(),
            "message-html": email.html(),
            "message-txt": email.text(),
            "campaign-type": "transac",
        });
        if let Some(SweegoCampaign(campaign)) = email.option::<SweegoCampaign>()? {
            body["campaign-id"] = campaign.into();
        }
        CLIENT
            .post(SEND_URL)
            .header("Api-Key", &self.api_key)
            .timeout(TIMEOUT_SECONDS.seconds())
            .json(body)
            .ensure_successful()
            .await?;

        Ok(SentMessage::default())
    }
}

fn recipient(address: &Address) -> Value {
    json!({ "email": address.email(), "name": address.name().unwrap_or_default() })
}
