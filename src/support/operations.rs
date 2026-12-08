//! The one place that looks across the whole pipeline. Every five minutes a scan first repairs the
//! payments whose webhook never arrived, so a payment resolved now never becomes a finding, then
//! records which payments and production rows stand still and mails the operations mailbox about
//! the findings no alert named yet.

use laravel::time::Timestamp;
use laravel::{db, mail};

use crate::config::services::Operations;
use crate::mail::OperationsAlert;
use crate::models::OperationsFinding;
use crate::support::{payments, production};

pub async fn scan() -> laravel::Result<()> {
    payments::reconcile().await?;

    let now = laravel::now().timestamp();
    let mut findings = payments::findings(now).await?;
    findings.extend(production::findings::findings(now).await?);
    let recorded = OperationsFinding::record(&findings, now).await?;

    alert(&recorded.unalerted, &recorded.new_ids, now).await
}

/// When the last scan recorded its findings; `None` before the first one.
pub async fn last_scan_at() -> laravel::Result<Option<Timestamp>> {
    db::table("operations_last_scan").value("finished_at").await
}

/// A finding is marked alerted only once its mail is queued, so a failure alerts again next scan.
async fn alert(unalerted: &[OperationsFinding], new_ids: &[i64], now: Timestamp) -> laravel::Result<()> {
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

    mail::to(recipients).queue(OperationsAlert::new(unalerted)?).await?;
    let ids: Vec<i64> = unalerted.iter().map(|finding| finding.id).collect();

    OperationsFinding::mark_alerted(&ids, now).await
}
