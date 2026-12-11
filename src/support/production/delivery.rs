use laravel::db;

use super::sftp;
use crate::mail::ProducerPdfNotification;
use crate::models::{
    MailKind, Order, OutboxMail, ProductionDelivery, ProductionDestination, ProductionJob, ProductionJobItem,
};
use crate::support::logging::error_details;

/// Pushes every generated artifact to its destinations, one attempt per open delivery and scan.
/// `delivered_at` is set only after the server accepted the file, and the producer's mail is
/// written to the outbox in the same commit: delivered and notified are one fact. A failure keeps the row open
/// with a bounded code, and one destination's failure never holds up a sibling.
pub async fn run() -> laravel::Result<()> {
    let deliveries = ProductionDelivery::query()
        .filter(ProductionDelivery::delivered_at.is_null() & ProductionDelivery::is_active())
        .with(ProductionDelivery::production_job)
        .order_by(ProductionDelivery::id)
        .get()
        .await?;

    for delivery in deliveries {
        let job = &delivery.production_job;
        if job.generated_at.is_none() || !delivery.start_attempt().await? {
            continue;
        }
        let outcome = deliver(&delivery, job).await.unwrap_or_else(|error| {
            tracing::error!(
                delivery_id = delivery.id,
                error = error_details(&error),
                "Production delivery failed unexpectedly"
            );
            Err("DELIVERY_FAILED")
        });
        if let Err(code) = outcome {
            if delivery.last_error_code.as_deref() != Some(code) {
                tracing::warn!(delivery_id = delivery.id, code, "Production delivery failed");
            }
            delivery.record_failure(code).await?;
            continue;
        }
        tracing::info!(
            delivery_id = delivery.id,
            destination_id = delivery.production_destination_id,
            attempt = delivery.attempt_count + 1,
            "Production delivery accepted"
        );
    }

    Ok(())
}

async fn deliver(delivery: &ProductionDelivery, job: &ProductionJob) -> laravel::Result<Result<(), &'static str>> {
    let Some(destination) = ProductionDestination::find(delivery.production_destination_id).await? else {
        return Ok(Err("DESTINATION_MISSING"));
    };
    if !destination.enabled {
        return Ok(Err("DESTINATION_DISABLED"));
    }
    let bytes = match job.artifact().await? {
        Ok(bytes) => bytes,
        Err(problem) => return Ok(Err(problem.code())),
    };
    if let Err(failure) = sftp::upload(&destination, &job.file_name, &bytes).await {
        return Ok(Err(failure.code()));
    }
    // The upload stands either way (delivery is at least once); without the order the next scan
    // repeats it together with the mail.
    let Some(order) = Order::find(job.order_id).await? else {
        return Ok(Err("SOURCE_NOT_FOUND"));
    };

    db::transaction(async |_| {
        if !delivery.mark_delivered().await? {
            return Ok(());
        }
        let Some(email) = destination.notification_email.as_deref() else {
            return Ok(());
        };
        let item_count: i64 = ProductionJobItem::query()
            .filter(ProductionJobItem::production_job_id.eq(job.id))
            .sum(ProductionJobItem::quantity)
            .await?
            .unwrap_or(0);
        let notification = ProducerPdfNotification::new(
            &order,
            &job.file_name,
            &destination.label,
            destination.notification_name.as_deref(),
            item_count,
        )?;

        OutboxMail::enqueue(
            MailKind::ProducerPdfNotification,
            [(
                email,
                destination.notification_name.as_deref().unwrap_or(&destination.label),
            )],
            Some(order.id),
            notification,
        )
        .await
    })
    .await?;

    Ok(Ok(()))
}
