use laravel::db::Condition;
use laravel::model::update;
use laravel::storage;

use super::split::supplier_article_number;
use super::{ProductionItem, ProductionOrder, pdf};
use crate::models::{ProductionChannel, ProductionJob, ProductionJobItem, sha256_hex};
use crate::support::logging::error_details;

/// Turns every open SFTP job into its immutable PDF exactly once: the live lines must still be
/// the split's snapshot, then the PDF is stored and its digest, `generated_at`, and `prepared_at`
/// recorded. From then on no change to master data or images touches the bytes. A crash between
/// the file and the record leaves an open job whose next attempt replaces the file, so the
/// digest always describes the bytes under the final path. A SPOD job never comes here.
pub async fn run() -> laravel::Result<()> {
    let jobs = ProductionJob::query()
        .filter(
            ProductionJob::generated_at.is_null()
                & ProductionJob::fulfillment_channel.eq(ProductionChannel::Sftp)
                & ProductionJob::is_active(),
        )
        .order_by(ProductionJob::id)
        .get()
        .await?;

    for job in jobs {
        let started = update!(ProductionJob::query().filter(open(job.id)) {
            generation_attempt_count += 1
        })
        .await?;
        if started == 0 {
            continue;
        }
        let code = match generate(&job).await? {
            Ok(true) => {
                tracing::info!(
                    job_id = job.id,
                    attempt = job.generation_attempt_count + 1,
                    "Production artifact generated"
                );
                continue;
            }
            Ok(false) => continue,
            Err(code) => code,
        };
        update!(ProductionJob::query().filter(open(job.id)) {
            last_generation_error_code: code
        })
        .await?;
    }

    Ok(())
}

/// `Ok(false)` when the job was generated or its production stopped meanwhile.
async fn generate(job: &ProductionJob) -> laravel::Result<Result<bool, &'static str>> {
    let order = match ProductionOrder::load(job.order_id).await {
        Ok(order) => order,
        Err(error) => return Ok(Err(error.code())),
    };
    let snapshot = ProductionJobItem::query()
        .filter(ProductionJobItem::production_job_id.eq(job.id))
        .order_by(ProductionJobItem::position)
        .get()
        .await?;
    if !matches_snapshot(&order.share(job.supplier_id), &snapshot) {
        tracing::warn!(
            job_id = job.id,
            order_id = job.order_id,
            supplier_id = job.supplier_id,
            "Production job items no longer match the split snapshot; refusing PDF generation"
        );
        return Ok(Err("ITEM_SET_CHANGED"));
    }
    let bytes = match pdf::render(&order, job.supplier_id).await? {
        Ok(bytes) => bytes,
        Err(error) => return Ok(Err(error.code())),
    };
    if let Err(error) = storage::put(&job.artifact_path(), bytes.as_slice()).await {
        tracing::error!(job_id = job.id, error = error_details(&error), "Artifact write failed");
        return Ok(Err("ARTIFACT_WRITE_FAILED"));
    }

    // For this channel "the document exists" and "the job may be shipped" are one moment...
    let completed = update!(ProductionJob::query().filter(open(job.id)) {
        content_sha256: sha256_hex(&bytes),
        generated_at: laravel::now(),
        prepared_at: laravel::now(),
        last_generation_error_code: None::<String>,
    })
    .await?;

    Ok(Ok(completed > 0))
}

/// Whether the lines routed to the supplier today are exactly the split's snapshot. An article
/// reassigned to another supplier meanwhile would otherwise silently drop out of the PDF.
fn matches_snapshot(share: &[&ProductionItem], snapshot: &[ProductionJobItem]) -> bool {
    !share.is_empty()
        && share.len() == snapshot.len()
        && share.iter().zip(snapshot).enumerate().all(|(index, (item, snap))| {
            snap.position as usize == index + 1
                && snap.article_name == item.line.article_name
                && snap.variant_name == item.line.variant_name
                && snap.supplier_article_number == supplier_article_number(item)
                && snap.quantity == item.line.quantity
        })
}

fn open(job_id: i64) -> Condition {
    ProductionJob::id.eq(job_id) & ProductionJob::generated_at.is_null() & ProductionJob::is_active()
}
