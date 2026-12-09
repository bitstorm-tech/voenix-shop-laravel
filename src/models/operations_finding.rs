use std::collections::HashMap;

use laravel::auth::policy;
use laravel::db::{self, values};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// What stands still. Each owning area reports its own kinds: payments, production, then mail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FindingKind {
    PaymentUnresolved,
    PaymentPaidOrderUnpaid,
    PaymentChargeback,
    ProductionRequestStalled,
    JobGenerationStalled,
    JobWithoutDestination,
    DeliveryStalled,
    SpodSubmissionStalled,
    SpodQuarantined,
    SpodRemoteAttention,
    ShipmentOverdue,
    SupplierWithoutDestination,
    EmailStalled,
    EmailFailedPermanently,
}

/// The row a finding is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SubjectType {
    Payment,
    Request,
    Job,
    Delivery,
    Supplier,
    Email,
}

/// One stalled row as a scan reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: FindingKind,
    pub subject_type: SubjectType,
    pub subject_id: i64,
    /// `None` for a supplier, which belongs to no order.
    pub order_id: Option<i64>,
    pub since: Timestamp,
    pub attempt_count: Option<i32>,
    pub last_error_code: Option<String>,
}

/// A finding the operations scan recorded. It is open while `resolved_at` is unset; a scan that no
/// longer reports it resolves it, and a finding that reappears later is a new row.
#[model]
pub struct OperationsFinding {
    pub id: i64,
    pub kind: FindingKind,
    pub subject_type: SubjectType,
    pub subject_id: i64,
    pub order_id: Option<i64>,
    pub since: Timestamp,
    pub attempt_count: Option<i32>,
    pub last_error_code: Option<String>,
    pub first_seen_at: Timestamp,
    pub last_seen_at: Timestamp,
    pub alerted_at: Option<Timestamp>,
    pub resolved_at: Option<Timestamp>,
}

/// What one scan changed: the open findings that still wait for an alert, and which of them are new.
pub struct Recorded {
    pub unalerted: Vec<OperationsFinding>,
    pub new_ids: Vec<i64>,
}

impl FindingKind {
    /// The SPOD channel already mails each of these state changes itself, so they are listed only.
    pub fn is_mailed(self) -> bool {
        !matches!(self, Self::SpodQuarantined | Self::SpodRemoteAttention)
    }

    /// What the kind means to the operations mailbox; a table of cases, so no provider text leaks.
    pub fn german_name(self) -> &'static str {
        match self {
            Self::PaymentUnresolved => "Zahlung seit über einer Stunde ohne Ergebnis",
            Self::PaymentPaidOrderUnpaid => "Zahlung bezahlt, Bestellung aber nicht",
            Self::PaymentChargeback => "Rückbuchung (Chargeback) gemeldet",
            Self::ProductionRequestStalled => "Produktionsanfrage wird nicht aufgeteilt",
            Self::JobGenerationStalled => "Produktions-PDF wird nicht erzeugt",
            Self::JobWithoutDestination => "Produktionsauftrag ohne Destination, wird nie übertragen",
            Self::DeliveryStalled => "SFTP-Übertragung kommt nicht an",
            Self::SpodSubmissionStalled => "SPOD-Auftrag wird nicht angelegt",
            Self::SpodQuarantined => "SPOD-Auftrag in Quarantäne",
            Self::SpodRemoteAttention => "SPOD-Auftrag braucht Aufmerksamkeit",
            Self::ShipmentOverdue => "Versand seit über sieben Tagen überfällig",
            Self::SupplierWithoutDestination => "Lieferant ohne aktive Destination",
            Self::EmailStalled => "Mail wird nicht zugestellt",
            Self::EmailFailedPermanently => "Mail endgültig gescheitert",
        }
    }
}

impl OperationsFinding {
    /// How long a resolved finding stays in the resolved list.
    const RESOLVED_LIST_DAYS: i64 = 7;

    /// Records what one scan reported, in one transaction: a new finding is inserted, an open one
    /// gets its attempts and error code refreshed and keeps `first_seen_at` and `since`, and every
    /// open finding the scan did not report is resolved. The scan time is stored with them.
    pub async fn record(findings: &[Finding], now: Timestamp) -> laravel::Result<Recorded> {
        db::transaction(async |_| {
            let mut open: HashMap<_, _> = Self::query()
                .filter(Self::resolved_at.is_null())
                .get()
                .await?
                .into_iter()
                .map(|row| ((row.kind, row.subject_type, row.subject_id), row))
                .collect();
            let mut seen = Vec::with_capacity(findings.len());
            let mut new_ids = Vec::new();
            for finding in findings {
                match open.remove(&(finding.kind, finding.subject_type, finding.subject_id)) {
                    Some(mut row) => {
                        update!(row {
                            last_seen_at: now,
                            attempt_count: finding.attempt_count,
                            last_error_code: finding.last_error_code.clone(),
                        })
                        .await?;
                        seen.push(row.id);
                    }
                    None => {
                        let row = create!(OperationsFinding {
                            kind: finding.kind,
                            subject_type: finding.subject_type,
                            subject_id: finding.subject_id,
                            order_id: finding.order_id,
                            since: finding.since,
                            attempt_count: finding.attempt_count,
                            last_error_code: finding.last_error_code.clone(),
                            first_seen_at: now,
                            last_seen_at: now,
                        })
                        .await?;
                        tracing::warn!(
                            kind = ?row.kind,
                            subject_type = ?row.subject_type,
                            subject_id = row.subject_id,
                            order_id = row.order_id,
                            last_error_code = row.last_error_code,
                            "New operations finding detected"
                        );
                        seen.push(row.id);
                        new_ids.push(row.id);
                    }
                }
            }
            let resolved: Vec<i64> = open.into_values().map(|row| row.id).collect();
            if !resolved.is_empty() {
                update!(Self::query().filter(Self::id.is_in(resolved)) { resolved_at: now }).await?;
            }
            let unalerted = Self::query()
                .filter(Self::id.is_in(seen) & Self::alerted_at.is_null())
                .order_by(Self::id)
                .get()
                .await?
                .into_iter()
                .filter(|row| row.kind.is_mailed())
                .collect();
            db::table("operations_last_scan")
                .upsert([values! { id: 1, finished_at: now }], ["id"], ["finished_at"])
                .await?;

            Ok(Recorded { unalerted, new_ids })
        })
        .await
    }

    pub async fn mark_alerted(ids: &[i64], now: Timestamp) -> laravel::Result<()> {
        update!(Self::query().filter(Self::id.is_in(ids)) { alerted_at: now }).await?;

        Ok(())
    }

    /// The open findings, or with `resolved` those resolved within the last seven days, newest first.
    pub async fn listed(resolved: bool) -> laravel::Result<Vec<OperationsFinding>> {
        let query = match resolved {
            true => Self::query()
                .filter(Self::resolved_at.ge(laravel::now().minus(Self::RESOLVED_LIST_DAYS.days()).timestamp())),
            false => Self::query().filter(Self::resolved_at.is_null()),
        };

        query
            .order_by(Self::first_seen_at.desc())
            .order_by(Self::id.desc())
            .get()
            .await
    }

    pub async fn open_of_order(order_id: i64) -> laravel::Result<Vec<OperationsFinding>> {
        Self::query()
            .filter(Self::order_id.eq(order_id) & Self::resolved_at.is_null())
            .order_by(Self::id)
            .get()
            .await
    }

    pub async fn open_count() -> laravel::Result<u64> {
        Self::query().filter(Self::resolved_at.is_null()).count().await
    }

    /// How many open findings each order has; an order without one is absent.
    pub async fn open_counts(order_ids: &[i64]) -> laravel::Result<HashMap<i64, u64>> {
        let order_ids = Self::query()
            .filter(Self::order_id.is_in(order_ids) & Self::resolved_at.is_null())
            .pluck(Self::order_id)
            .await?;
        let mut counts = HashMap::new();
        for order_id in order_ids.into_iter().flatten() {
            *counts.entry(order_id).or_default() += 1;
        }

        Ok(counts)
    }
}

pub struct OperationsFindingPolicy;

#[policy]
impl OperationsFindingPolicy {
    pub fn view(user: &User) -> bool {
        user.is_admin
    }
}
