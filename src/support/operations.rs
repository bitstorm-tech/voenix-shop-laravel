//! The one place that looks across the whole pipeline. Every five minutes a scan first repairs the
//! payments whose webhook never arrived, so a payment resolved now never becomes a finding, then
//! records which payments, production rows and mails stand still and mails the operations mailbox
//! about the findings no alert named yet.

use laravel::db;
use laravel::time::Timestamp;

use crate::config::services::Operations;
use crate::mail::OperationsAlert;
use crate::models::{MailKind, OperationsFinding, OutboxMail, SubjectType};
use crate::support::{outbox, payments, production};

pub async fn scan() -> laravel::Result<()> {
    payments::reconcile().await?;

    let now = laravel::now().timestamp();
    let mut findings = payments::findings(now).await?;
    findings.extend(production::findings::findings(now).await?);
    findings.extend(outbox::findings(now).await?);
    let recorded = OperationsFinding::record(&findings, now).await?;

    alert(&recorded.unalerted, &recorded.new_ids, now).await
}

/// When the last scan recorded its findings; `None` before the first one.
pub async fn last_scan_at() -> laravel::Result<Option<Timestamp>> {
    db::table("operations_last_scan").value("finished_at").await
}

/// A finding is marked alerted in the transaction that writes its mail, so a failure alerts again
/// next scan. A stuck operations alert is listed only: mailing it would add one more alert to the
/// broken outbox on every scan.
async fn alert(unalerted: &[OperationsFinding], new_ids: &[i64], now: Timestamp) -> laravel::Result<()> {
    let stuck_alerts = stuck_operations_alerts(unalerted).await?;
    let unalerted: Vec<OperationsFinding> = unalerted
        .iter()
        .filter(|finding| !(finding.subject_type == SubjectType::Email && stuck_alerts.contains(&finding.subject_id)))
        .cloned()
        .collect();
    if unalerted.is_empty() {
        return Ok(());
    }
    let recipients = laravel::config().section::<Operations>().alert_emails();
    if recipients.is_empty() {
        for finding in unalerted.iter().filter(|finding| new_ids.contains(&finding.id)) {
            tracing::error!(
                kind = ?finding.kind,
                subject_type = ?finding.subject_type,
                subject_id = finding.subject_id,
                "An operations finding is not mailed, because no alert address is set"
            );
        }
        return Ok(());
    }

    let ids: Vec<i64> = unalerted.iter().map(|finding| finding.id).collect();
    db::transaction(async |_| {
        OutboxMail::enqueue(
            MailKind::OperationsAlert,
            &recipients,
            None,
            OperationsAlert::new(&unalerted)?,
        )
        .await?;
        OperationsFinding::mark_alerted(&ids, now).await
    })
    .await
}

async fn stuck_operations_alerts(findings: &[OperationsFinding]) -> laravel::Result<Vec<i64>> {
    let ids: Vec<i64> = findings
        .iter()
        .filter(|finding| finding.subject_type == SubjectType::Email)
        .map(|finding| finding.subject_id)
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    OutboxMail::query()
        .filter(OutboxMail::id.is_in(ids) & OutboxMail::kind.eq(MailKind::OperationsAlert))
        .pluck(OutboxMail::id)
        .await
}
