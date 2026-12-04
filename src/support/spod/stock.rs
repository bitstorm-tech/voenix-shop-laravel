//! The partner's stock of the SPOD variants. The scheduler reads every SPOD destination's whole
//! listing every 15 minutes, and a checkout reads its own lines once more right before it places the
//! order; the catalog then hides and refuses what is sold out. A partner that does not answer
//! changes nothing, so an outage never empties the shop or blocks a checkout.

use std::collections::HashMap;

use laravel::model::update;
use laravel::prelude::*;
use laravel::task;

use crate::models::{ProductionChannel, ProductionDestination, SpodArticle, SpodVariant};
use crate::support::spod::client::{PAGE_LIMIT, SpodApi, SpodResult};

/// 10 000 SKUs, far beyond any catalog; a listing that keeps going is not trusted as complete.
const MAX_PAGES: usize = 100;

/// Reads and stores the stock of every SPOD destination, enabled or not: its articles may be on
/// sale either way.
pub async fn scan() -> laravel::Result<()> {
    let destinations = ProductionDestination::query()
        .filter(ProductionDestination::channel.eq(ProductionChannel::Spod))
        .order_by(ProductionDestination::id)
        .get()
        .await?;
    for destination in destinations {
        let Some(environment) = destination.environment else {
            continue;
        };
        let api = SpodApi::of(&destination, environment);
        let Ok((listing, complete)) = listing(&api).await else {
            tracing::warn!(
                destination = destination.id,
                "SPOD stock not answered; the stored stock stays"
            );
            continue;
        };
        if !complete {
            tracing::warn!(
                destination = destination.id,
                "SPOD stock listing incomplete; no SKU counts as gone"
            );
        }
        let changed = record(&api, &listing, complete).await?;
        if changed > 0 {
            tracing::info!(destination = destination.id, changed, "SPOD stock updated");
        }
    }

    Ok(())
}

/// Reads the stock of the SPOD variants among `variant_ids` and stores what the partner answers
/// within five seconds altogether; the rest keeps its stored stock.
pub async fn refresh(variant_ids: Vec<i64>) -> laravel::Result<()> {
    let variants = SpodVariant::query()
        .filter(SpodVariant::id.is_in(variant_ids) & SpodVariant::sku.is_not_null())
        .with(SpodVariant::spod_article)
        .get()
        .await?;
    if variants.is_empty() {
        return Ok(());
    }
    let destinations = ProductionDestination::query()
        .filter(
            ProductionDestination::channel.eq(ProductionChannel::Spod)
                & ProductionDestination::id.is_in(
                    variants
                        .iter()
                        .map(|variant| variant.spod_article.production_destination_id)
                        .collect::<Vec<_>>(),
                ),
        )
        .get()
        .await?;
    let mut reads = Vec::new();
    for destination in destinations {
        let Some(environment) = destination.environment else {
            continue;
        };
        // An article of the other environment is swept inactive by the next catalog sync anyway...
        let skus: Vec<&str> = variants
            .iter()
            .filter(|variant| {
                let article: &SpodArticle = &variant.spod_article;
                article.production_destination_id == destination.id && article.environment == environment
            })
            .filter_map(|variant| variant.sku.as_deref())
            .collect();
        reads.push((SpodApi::of(&destination, environment), skus, HashMap::new()));
    }

    let _ = task::timeout(5.seconds(), async {
        for (api, skus, read) in &mut reads {
            for sku in skus.iter() {
                if let Ok(quantity) = api.stock_of(sku).await {
                    read.insert((*sku).to_owned(), quantity);
                }
            }
        }
    })
    .await;
    for (api, _, read) in &reads {
        record(api, read, false).await?;
    }

    Ok(())
}

/// The whole listing and whether it is complete; an error when a page was not answered.
async fn listing(api: &SpodApi) -> SpodResult<(HashMap<String, i32>, bool)> {
    let mut listing = HashMap::new();
    for page in 0..MAX_PAGES {
        let answer = api.stock(PAGE_LIMIT, page * PAGE_LIMIT).await?;
        let last = answer.items.is_empty() || (page + 1) * PAGE_LIMIT >= answer.count;
        listing.extend(answer.items);
        if last {
            let complete = listing.len() == answer.count;
            return Ok((listing, complete));
        }
    }

    Ok((listing, false))
}

/// Stores `stock` (SKU → quantity) on the variants of the destination's articles in its
/// environment. A complete listing also stores `0` on every variant whose SKU it lacks: the partner
/// no longer sells it. A partial one touches only the SKUs it names. Answers how many changed.
async fn record(api: &SpodApi, stock: &HashMap<String, i32>, complete: bool) -> laravel::Result<usize> {
    if !complete && stock.is_empty() {
        return Ok(0);
    }
    let variants = SpodVariant::query()
        .filter(
            SpodVariant::sku.is_not_null()
                & SpodVariant::spod_article.exists_where(
                    SpodArticle::production_destination_id.eq(api.destination_id)
                        & SpodArticle::environment.eq(api.environment),
                ),
        )
        .get()
        .await?;
    let mut changed = 0;
    for variant in variants {
        let listed = variant.sku.as_ref().and_then(|sku| stock.get(sku)).copied();
        let Some(quantity) = listed.or(complete.then_some(0)) else {
            continue;
        };
        if variant.spod_stock != Some(quantity) {
            update!(SpodVariant::query().filter(SpodVariant::id.eq(variant.id)) { spod_stock: quantity }).await?;
            changed += 1;
        }
    }

    Ok(changed)
}
