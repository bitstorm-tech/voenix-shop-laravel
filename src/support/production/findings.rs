use std::collections::HashSet;

use laravel::prelude::*;
use laravel::time::{Span, Timestamp};

use crate::models::{
    CreateState, Finding, FindingKind, ProductionChannel, ProductionDelivery, ProductionDestination, ProductionJob,
    ProductionRequest, ProductionSpodOrder, RemoteState, SubjectType, Supplier,
};
use crate::support::production::spod::PERMANENT_FAILURES;

/// A row whose stage failed this often is stalled, however young it is.
const STALLED_ATTEMPTS: i32 = 3;

/// The pipeline's rows that stand still at `now`: a request that does not split, an SFTP job
/// without its document or without any delivery, a delivery that does not arrive, a SPOD job that
/// is not submitted, quarantined, or flagged by the partner, a prepared job nobody ships; and a
/// supplier without an enabled destination, whose next order could not reach it. A cancelled
/// order's production raises none of the shop's own work, only the two SPOD findings that point at
/// a partner order which may still be active.
pub async fn findings(now: Timestamp) -> laravel::Result<Vec<Finding>> {
    let mut findings = requests(now).await?;
    findings.extend(jobs(now).await?);
    findings.extend(deliveries(now).await?);
    findings.extend(suppliers_without_destination(now).await?);

    Ok(findings)
}

async fn requests(now: Timestamp) -> laravel::Result<Vec<Finding>> {
    let requests = ProductionRequest::query()
        .filter(ProductionRequest::is_open())
        .order_by(ProductionRequest::id)
        .get()
        .await?;

    Ok(requests
        .into_iter()
        .filter(|request| {
            older_than(request.created_at, now, 15.minutes()) || request.attempt_count >= STALLED_ATTEMPTS
        })
        .map(|request| Finding {
            kind: FindingKind::ProductionRequestStalled,
            subject_type: SubjectType::Request,
            subject_id: request.id,
            order_id: Some(request.order_id),
            since: request.created_at,
            attempt_count: Some(request.attempt_count),
            last_error_code: request.last_error_code,
        })
        .collect())
}

async fn jobs(now: Timestamp) -> laravel::Result<Vec<Finding>> {
    let jobs = ProductionJob::query()
        .with(ProductionJob::production_spod_order)
        .with_count(ProductionJob::production_deliveries)
        .filter(
            ProductionJob::shipped_at.is_null()
                | ProductionJob::production_spod_order
                    .exists_where(ProductionSpodOrder::create_state.eq(CreateState::OutcomeUnknown)),
        )
        .filter(
            ProductionJob::is_active()
                | ProductionJob::production_spod_order.exists_where(
                    ProductionSpodOrder::create_state.eq(CreateState::OutcomeUnknown)
                        | ProductionSpodOrder::remote_state.eq(RemoteState::NeedsAction),
                ),
        )
        .order_by(ProductionJob::id)
        .get()
        .await?;
    let stopped: HashSet<i64> = ProductionRequest::query()
        .filter(
            ProductionRequest::order_id.is_in(jobs.iter().map(|job| job.order_id).collect::<Vec<_>>())
                & ProductionRequest::cancelled_at.is_not_null(),
        )
        .pluck(ProductionRequest::order_id)
        .await?
        .into_iter()
        .collect();

    let mut findings = Vec::new();
    for job in jobs {
        let mut finding = |kind, since, attempt_count, last_error_code: Option<&String>| {
            findings.push(Finding {
                kind,
                subject_type: SubjectType::Job,
                subject_id: job.id,
                order_id: Some(job.order_id),
                since,
                attempt_count,
                last_error_code: last_error_code.cloned(),
            });
        };
        let spod = job.production_spod_order.as_ref();
        let create_state = spod.map(|order| order.create_state);
        // A SPOD job's attempts are its partner order's; there are none before the first attempt...
        let spod_attempts = spod.map_or(0, |order| order.attempt_count);
        let spod_error = spod.and_then(|order| order.last_error_code.as_ref());
        let sftp = job.fulfillment_channel == ProductionChannel::Sftp;
        let cancelled = stopped.contains(&job.order_id);

        if !cancelled
            && sftp
            && job.generated_at.is_none()
            && (older_than(job.created_at, now, 15.minutes())
                || job.generation_attempt_count >= STALLED_ATTEMPTS
                || job.last_generation_error_code.as_deref() == Some("ITEM_SET_CHANGED"))
        {
            finding(
                FindingKind::JobGenerationStalled,
                job.created_at,
                Some(job.generation_attempt_count),
                job.last_generation_error_code.as_ref(),
            );
        }
        // The split creates an SFTP job's deliveries with it, so none means the supplier had no
        // enabled destination then; one configured later does not reach this job...
        if !cancelled && sftp && job.production_deliveries.count() == 0 && job.shipped_at.is_none() {
            finding(FindingKind::JobWithoutDestination, job.created_at, None, None);
        }
        if !cancelled
            && !sftp
            && job.prepared_at.is_none()
            && create_state != Some(CreateState::OutcomeUnknown)
            && (older_than(job.created_at, now, 1.hour())
                || spod_attempts >= STALLED_ATTEMPTS
                || spod_error.is_some_and(|code| PERMANENT_FAILURES.contains(&code.as_str())))
        {
            finding(
                FindingKind::SpodSubmissionStalled,
                job.created_at,
                Some(spod_attempts),
                spod_error,
            );
        }
        if create_state == Some(CreateState::OutcomeUnknown) {
            finding(
                FindingKind::SpodQuarantined,
                job.created_at,
                Some(spod_attempts),
                spod_error,
            );
        }
        // The state change has no timestamp of its own; the partner order's row is the oldest fact...
        // On a cancelled order the partner's CANCELLED is the expected cleanup, NEEDS_ACTION is not.
        if let Some(order) = spod
            && (order.remote_state == Some(RemoteState::NeedsAction)
                || (!cancelled && order.remote_state == Some(RemoteState::Cancelled)))
            && job.shipped_at.is_none()
        {
            finding(FindingKind::SpodRemoteAttention, order.created_at, None, None);
        }
        if !cancelled
            && let Some(prepared_at) = job.prepared_at
            && older_than(prepared_at, now, 7.days())
            && job.shipped_at.is_none()
        {
            finding(FindingKind::ShipmentOverdue, prepared_at, None, None);
        }
    }

    Ok(findings)
}

/// Only deliveries of generated jobs count: a delivery cannot start before its document exists,
/// so a stalled generation is one finding, not one per destination.
async fn deliveries(now: Timestamp) -> laravel::Result<Vec<Finding>> {
    let deliveries = ProductionDelivery::query()
        .with(ProductionDelivery::production_job)
        .filter(ProductionDelivery::delivered_at.is_null() & ProductionDelivery::is_active())
        .has_where(
            ProductionDelivery::production_job,
            ProductionJob::generated_at.is_not_null(),
        )
        .order_by(ProductionDelivery::id)
        .get()
        .await?;

    Ok(deliveries
        .into_iter()
        .filter_map(|delivery| {
            let generated_at = delivery.production_job.generated_at?;
            let stalled = older_than(generated_at, now, 1.hour()) || delivery.attempt_count >= STALLED_ATTEMPTS;
            stalled.then(|| Finding {
                kind: FindingKind::DeliveryStalled,
                subject_type: SubjectType::Delivery,
                subject_id: delivery.id,
                order_id: Some(delivery.production_job.order_id),
                since: generated_at,
                attempt_count: Some(delivery.attempt_count),
                last_error_code: delivery.last_error_code,
            })
        })
        .collect())
}

/// Any enabled destination, of either channel, lets the split route the supplier's next job.
async fn suppliers_without_destination(now: Timestamp) -> laravel::Result<Vec<Finding>> {
    let routed: HashSet<i64> = ProductionDestination::query()
        .filter(ProductionDestination::enabled.eq(true))
        .pluck(ProductionDestination::supplier_id)
        .await?
        .into_iter()
        .collect();
    let suppliers = Supplier::query().order_by(Supplier::id).pluck(Supplier::id).await?;

    Ok(suppliers
        .into_iter()
        .filter(|id| !routed.contains(id))
        // Suppliers keep no timestamp that says since when; the first scan that sees it is the earliest fact...
        .map(|id| Finding {
            kind: FindingKind::SupplierWithoutDestination,
            subject_type: SubjectType::Supplier,
            subject_id: id,
            order_id: None,
            since: now,
            attempt_count: None,
            last_error_code: None,
        })
        .collect())
}

fn older_than(at: Timestamp, now: Timestamp, age: Span) -> bool {
    at < now.minus(age)
}
