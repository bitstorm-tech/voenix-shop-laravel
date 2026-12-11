//! Sends the outbox. Every open mail that is due gets one attempt per run, oldest first. A
//! transient failure retries with a growing pause (1, 2, 4 … 60 min, ten attempts, about 4 h);
//! a provider's final refusal, or the tenth failure, ends the mail. Delivery is at least once: a
//! crash between the provider's acceptance and `sent_at` sends the mail again.

use laravel::http::client;
use laravel::mail::{self, Address, Message};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Finding, FindingKind, MailContent, OutboxMail, SubjectType};
use crate::support::sweego::SweegoCampaign;

pub const MAX_ATTEMPTS: i32 = 10;
/// An open mail older than this is stalled, whatever its attempts say.
const STALLED_AFTER_MINUTES: i64 = 60;
/// An open mail that failed this often is stalled, however young it is.
const STALLED_ATTEMPTS: i32 = 3;
/// How long a permanently failed mail stays an open finding.
const FAILED_VISIBLE_DAYS: i64 = 7;

pub async fn send_due() -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let due = OutboxMail::query()
        .filter(
            OutboxMail::sent_at.is_null()
                & OutboxMail::failed_permanently_at.is_null()
                & (OutboxMail::next_attempt_at.is_null() | OutboxMail::next_attempt_at.le(now)),
        )
        .order_by(OutboxMail::id)
        .get()
        .await?;

    for outbox_mail in due {
        let started = update!(OutboxMail::query().filter(OutboxMail::open(outbox_mail.id)) {
            attempt_count += 1
        })
        .await?;
        if started == 0 {
            continue;
        }
        let attempt = outbox_mail.attempt_count + 1;
        let open = OutboxMail::query().filter(OutboxMail::open(outbox_mail.id));
        match send(&outbox_mail).await {
            Ok(()) => {
                update!(open {
                    sent_at: laravel::now(),
                    content: None::<MailContent>,
                    next_attempt_at: None::<Timestamp>,
                    last_error_code: None::<String>,
                })
                .await?;
                tracing::info!(id = outbox_mail.id, kind = ?outbox_mail.kind, attempt, "Outbox mail sent");
            }
            Err(code) if is_permanent(&code) || attempt >= MAX_ATTEMPTS => {
                update!(open {
                    failed_permanently_at: laravel::now(),
                    next_attempt_at: None::<Timestamp>,
                    last_error_code: &code,
                })
                .await?;
                tracing::error!(id = outbox_mail.id, kind = ?outbox_mail.kind, attempt, code, "Outbox mail failed permanently");
            }
            Err(code) => {
                update!(open {
                    next_attempt_at: laravel::now().plus(retry_delay_minutes(attempt).minutes()),
                    last_error_code: &code,
                })
                .await?;
                tracing::warn!(id = outbox_mail.id, kind = ?outbox_mail.kind, attempt, code, "Outbox mail will be retried");
            }
        }
    }

    Ok(())
}

/// Every open mail older than an hour or failed three times (`EMAIL_STALLED`), and every mail that
/// failed permanently within the last seven days (`EMAIL_FAILED_PERMANENTLY`).
pub async fn findings(now: Timestamp) -> laravel::Result<Vec<Finding>> {
    let stalled_before = now.minus(STALLED_AFTER_MINUTES.minutes());
    let failed_after = now.minus(FAILED_VISIBLE_DAYS.days());
    let mails = OutboxMail::query()
        .filter(
            OutboxMail::sent_at.is_null()
                & ((OutboxMail::failed_permanently_at.is_null()
                    & (OutboxMail::created_at.lt(stalled_before) | OutboxMail::attempt_count.ge(STALLED_ATTEMPTS)))
                    | OutboxMail::failed_permanently_at.ge(failed_after)),
        )
        .order_by(OutboxMail::id)
        .get()
        .await?;

    Ok(mails
        .into_iter()
        .map(|outbox_mail| Finding {
            kind: match outbox_mail.failed_permanently_at {
                Some(_) => FindingKind::EmailFailedPermanently,
                None => FindingKind::EmailStalled,
            },
            subject_type: SubjectType::Email,
            subject_id: outbox_mail.id,
            order_id: outbox_mail.order_id,
            since: outbox_mail.failed_permanently_at.unwrap_or(outbox_mail.created_at),
            attempt_count: Some(outbox_mail.attempt_count),
            last_error_code: outbox_mail.last_error_code,
        })
        .collect())
}

/// The pause after a failed attempt: 1, 2, 4 … minutes, at most an hour.
pub fn retry_delay_minutes(attempt: i32) -> i64 {
    2_i64.pow(attempt.clamp(1, 7) as u32 - 1).min(60)
}

async fn send(outbox_mail: &OutboxMail) -> Result<(), String> {
    let Some(content) = &outbox_mail.content else {
        return Err("CONTENT_MISSING".to_owned());
    };
    let mut message = Message::new().subject(&content.subject);
    if let Some(html) = &content.html {
        message = message.html(html.clone());
    }
    if let Some(text) = &content.text {
        message = message.text(text.clone());
    }
    let mut recipient = Address::new(&outbox_mail.recipients);
    if let Some(name) = &content.recipient_name {
        recipient = recipient.with_name(name);
    }

    mail::to(recipient)
        .send(message.with(SweegoCampaign(format!("voenix-email-{}", outbox_mail.id))))
        .await
        .map(|_| ())
        .map_err(|error| error_code(&error))
}

/// A bounded code; never the error's text, which could quote the mail.
fn error_code(error: &laravel::Error) -> String {
    match error.downcast_ref::<client::Error>() {
        Some(client::Error::Status(response)) => format!("PROVIDER_HTTP_{}", response.status().as_u16()),
        Some(client::Error::Connection(_)) => "PROVIDER_UNREACHABLE".to_owned(),
        _ => "SEND_FAILED".to_owned(),
    }
}

/// Any `4xx` but `408` and `429`: asking again gets the same refusal.
fn is_permanent(code: &str) -> bool {
    code.strip_prefix("PROVIDER_HTTP_")
        .and_then(|status| status.parse::<u16>().ok())
        .is_some_and(|status| (400..500).contains(&status) && status != 408 && status != 429)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_double_up_to_an_hour_over_about_four_hours() {
        let delays: Vec<i64> = (1..MAX_ATTEMPTS).map(retry_delay_minutes).collect();
        assert_eq!(delays, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(delays.iter().sum::<i64>(), 243);
    }

    #[test]
    fn only_a_final_refusal_is_permanent() {
        assert!(is_permanent("PROVIDER_HTTP_400"));
        assert!(is_permanent("PROVIDER_HTTP_422"));
        assert!(!is_permanent("PROVIDER_HTTP_408"));
        assert!(!is_permanent("PROVIDER_HTTP_429"));
        assert!(!is_permanent("PROVIDER_HTTP_503"));
        assert!(!is_permanent("PROVIDER_UNREACHABLE"));
    }
}
