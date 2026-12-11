use laravel::db::{self, values};

use super::{ProductionItem, ProductionOrder};
use crate::models::{ProductionChannel, ProductionDestination, ProductionJob, ProductionRequest};
use crate::support::logging::error_details;

/// Splits every open request into one job per supplier, suppliers in first-appearance order. A
/// line without a supplier keeps the whole request open: jobs for the rest could later have a
/// line attached whose PDF already exists, and that line would never be produced.
pub async fn run() -> laravel::Result<()> {
    let requests = ProductionRequest::query()
        .filter(ProductionRequest::processed_at.is_null())
        .order_by(ProductionRequest::id)
        .get()
        .await?;

    for request in requests {
        if !request.start_attempt().await? {
            continue;
        }
        let order = match ProductionOrder::load(request.order_id).await {
            Ok(order) => order,
            Err(error) => {
                request.record_failure(error.code()).await?;
                continue;
            }
        };
        let Some(shares) = shares_by_supplier(&order) else {
            request.record_failure("ITEM_WITHOUT_SUPPLIER").await?;
            continue;
        };

        match db::transaction(async |_| complete(&request, &shares).await).await {
            Ok(without_destination) => {
                for supplier_id in without_destination {
                    tracing::warn!(
                        request_id = request.id,
                        supplier_id,
                        "Supplier has no enabled destination; job created without deliveries"
                    );
                }
                tracing::info!(
                    request_id = request.id,
                    jobs = shares.len(),
                    attempt = request.attempt_count + 1,
                    "Production request split"
                );
            }
            Err(error) => {
                tracing::error!(
                    request_id = request.id,
                    error = error_details(&error),
                    "Production request split failed"
                );
                request.record_failure("SPLIT_FAILED").await?;
            }
        }
    }

    Ok(())
}

type Share<'a> = (i64, Vec<&'a ProductionItem>);

pub(super) fn shares_by_supplier(order: &ProductionOrder) -> Option<Vec<Share<'_>>> {
    let mut shares: Vec<Share<'_>> = Vec::new();
    for item in &order.items {
        let supplier_id = item.supplier_id?;
        match shares.iter_mut().find(|(id, _)| *id == supplier_id) {
            Some((_, items)) => items.push(item),
            None => shares.push((supplier_id, vec![item])),
        }
    }

    Some(shares)
}

/// One transaction: every job with its channel and item snapshot, one delivery per enabled
/// destination of every SFTP job, and the request marked processed. A supplier with an enabled
/// SPOD destination gets a SPOD job without deliveries; channel and deliveries are frozen with the
/// job. Every insert ignores a duplicate, so a repeated split heals. Answers the SFTP suppliers
/// without any enabled destination: their job exists, and nobody receives it.
async fn complete(request: &ProductionRequest, shares: &[Share<'_>]) -> laravel::Result<Vec<i64>> {
    let supplier_ids: Vec<i64> = shares.iter().map(|(supplier_id, _)| *supplier_id).collect();
    let destinations = ProductionDestination::query()
        .filter(
            ProductionDestination::supplier_id.is_in(supplier_ids.clone()) & ProductionDestination::enabled.eq(true),
        )
        .order_by(ProductionDestination::id)
        .get()
        .await?;
    let destinations_of = |supplier_id: i64| {
        destinations
            .iter()
            .filter(move |destination| destination.supplier_id == supplier_id)
    };
    let channel_of = |supplier_id: i64| {
        if destinations_of(supplier_id).any(|destination| destination.channel == ProductionChannel::Spod) {
            ProductionChannel::Spod
        } else {
            ProductionChannel::Sftp
        }
    };

    let jobs: Vec<_> = supplier_ids
        .iter()
        .map(|&supplier_id| {
            values! {
                order_id: request.order_id,
                supplier_id: supplier_id,
                fulfillment_channel: channel_of(supplier_id),
                file_name: ProductionJob::pdf_file_name(request.order_id),
            }
        })
        .collect();
    db::table("production_jobs").insert_or_ignore(jobs).await?;
    let job_ids: Vec<(i64, i64)> = ProductionJob::query()
        .filter(ProductionJob::order_id.eq(request.order_id))
        .get()
        .await?
        .into_iter()
        .map(|job| (job.supplier_id, job.id))
        .collect();
    let job_id = |supplier_id: i64| {
        job_ids
            .iter()
            .find(|(id, _)| *id == supplier_id)
            .map(|(_, job_id)| *job_id)
            .expect("the split's jobs exist in its own transaction")
    };

    let items: Vec<_> = shares
        .iter()
        .flat_map(|(supplier_id, items)| {
            items.iter().enumerate().map(move |(index, item)| {
                values! {
                    production_job_id: job_id(*supplier_id),
                    position: index as i32 + 1,
                    article_name: item.line.article_name.clone(),
                    variant_name: item.line.variant_name.clone(),
                    supplier_article_number: supplier_article_number(item),
                    quantity: item.line.quantity,
                }
            })
        })
        .collect();
    db::table("production_job_items").insert_or_ignore(items).await?;

    let pushed: Vec<i64> = supplier_ids
        .iter()
        .copied()
        .filter(|&supplier_id| channel_of(supplier_id) == ProductionChannel::Sftp)
        .collect();
    let deliveries: Vec<_> = pushed
        .iter()
        .flat_map(|&supplier_id| {
            destinations_of(supplier_id).map(move |destination| {
                values! {
                    production_job_id: job_id(supplier_id),
                    production_destination_id: destination.id,
                }
            })
        })
        .collect();
    if !deliveries.is_empty() {
        db::table("production_deliveries").insert_or_ignore(deliveries).await?;
    }
    request.mark_processed().await?;

    Ok(pushed
        .into_iter()
        .filter(|&supplier_id| destinations_of(supplier_id).next().is_none())
        .collect())
}

/// A blank supplier article number is none.
pub fn supplier_article_number(item: &ProductionItem) -> Option<String> {
    item.line
        .supplier_article_number
        .clone()
        .filter(|number| !number.trim().is_empty())
}
