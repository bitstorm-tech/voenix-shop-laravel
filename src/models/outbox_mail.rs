use laravel::crypt::Encrypted;
use laravel::db::{self, Condition};
use laravel::mail::{self, Address, Mailable};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// The mails that report a business change and therefore go through the outbox. Account mails stay
/// on the framework's queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MailKind {
    OrderConfirmation,
    ProducerPdfNotification,
    ShippingNotification,
    SpodOpsAlert,
    OperationsAlert,
    MagicCoinRequestAlert,
    MagicCoinsGranted,
}

/// The rendered mail. It can carry links that are credentials, so it is stored encrypted and
/// dropped once the mail is sent.
#[derive(Clone, Debug, Serialize, Deserialize, db::Json)]
pub struct MailContent {
    pub subject: String,
    pub html: Option<String>,
    pub text: Option<String>,
    #[serde(default)]
    pub recipient_name: Option<String>,
}

/// One mail in the outbox. It is open until it is sent or has failed permanently; see
/// `support::outbox` for the sending and its retry plan.
#[model(table = "outbox_mails")]
pub struct OutboxMail {
    pub id: i64,
    pub kind: MailKind,
    /// One address; the name is in `content`.
    pub recipients: String,
    pub order_id: Option<i64>,
    #[serde(skip)]
    pub content: Option<Encrypted<MailContent>>,
    pub created_at: Timestamp,
    pub sent_at: Option<Timestamp>,
    #[default]
    pub attempt_count: i32,
    pub next_attempt_at: Option<Timestamp>,
    pub failed_permanently_at: Option<Timestamp>,
    pub last_error_code: Option<String>,
}

impl OutboxMail {
    /// Renders the mail and stores one copy per recipient in the caller's transaction, so a rollback
    /// discards them together with the change they report, and one refused address holds up no
    /// other. `order_id` lists the mail in that order's timeline.
    pub async fn enqueue(
        kind: MailKind,
        recipients: impl IntoIterator<Item = impl Into<Address>>,
        order_id: Option<i64>,
        mailable: impl Mailable,
    ) -> laravel::Result<()> {
        let email = mail::render(mailable)?;
        for recipient in recipients {
            let recipient = recipient.into();
            create!(OutboxMail {
                kind,
                recipients: recipient.email(),
                order_id,
                content: (MailContent {
                    subject: email.subject().to_owned(),
                    html: email.html().map(str::to_owned),
                    text: email.text().map(str::to_owned),
                    // The mailer refuses a name with a line break, and the mail matters more than the name.
                    recipient_name: recipient
                        .name()
                        .filter(|name| !name.chars().any(char::is_control))
                        .map(str::to_owned),
                }),
            })
            .await?;
        }

        Ok(())
    }

    /// The mails of one order, oldest first.
    pub async fn of_order(order_id: i64) -> laravel::Result<Vec<OutboxMail>> {
        Self::query()
            .filter(Self::order_id.eq(order_id))
            .order_by(Self::id)
            .get()
            .await
    }

    pub fn open(id: i64) -> Condition {
        Self::id.eq(id) & Self::sent_at.is_null() & Self::failed_permanently_at.is_null()
    }
}
