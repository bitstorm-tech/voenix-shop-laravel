use laravel::crypt::Encrypted;
use laravel::db::{self, Condition};
use laravel::mail::{self, Mailable};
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
}

/// One mail in the outbox. It is open until it is sent or has failed permanently; see
/// `support::outbox` for the sending and its retry plan.
#[model(table = "outbox_mails")]
pub struct OutboxMail {
    pub id: i64,
    pub kind: MailKind,
    /// Comma-separated addresses.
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
    /// Renders the mail and stores it in the caller's transaction, so a rollback discards it together
    /// with the change it reports. `order_id` lists the mail in that order's timeline.
    pub async fn enqueue(
        kind: MailKind,
        recipients: &[impl AsRef<str>],
        order_id: Option<i64>,
        mailable: impl Mailable,
    ) -> laravel::Result<()> {
        let email = mail::render(mailable)?;
        let recipients: Vec<&str> = recipients.iter().map(AsRef::as_ref).collect();
        create!(OutboxMail {
            kind,
            recipients: recipients.join(","),
            order_id,
            content: (MailContent {
                subject: email.subject().to_owned(),
                html: email.html().map(str::to_owned),
                text: email.text().map(str::to_owned),
            }),
        })
        .await?;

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
