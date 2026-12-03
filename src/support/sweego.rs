use laravel::http::client;
use laravel::mail::{Address, Email, SentMessage, Transport};
use serde_json::{Value, json};

/// Delivers mail through Sweego's transactional API.
pub struct SweegoTransport {
    pub api_key: String,
}

impl Transport for SweegoTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        client::post("https://api.sweego.io/send")
            .header("Api-Key", &self.api_key)
            .json(json!({
                "channel": "email",
                "provider": "sweego",
                "recipients": email.to().iter().map(recipient).collect::<Vec<_>>(),
                "from": recipient(email.from()),
                "subject": email.subject(),
                "message-html": email.html(),
                "message-txt": email.text(),
                "campaign-type": "transac",
            }))
            .ensure_successful()
            .await?;

        Ok(SentMessage::default())
    }
}

fn recipient(address: &Address) -> Value {
    json!({ "email": address.email(), "name": address.name().unwrap_or_default() })
}
