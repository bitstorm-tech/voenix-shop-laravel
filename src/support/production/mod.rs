//! Production turns a paid order into the work of its suppliers. The paid transition writes one
//! request; a scan every minute then runs four idempotent stages in order: the split into one job
//! per supplier, the PDF of every SFTP job, its upload to the supplier's servers, and the order of
//! every SPOD job at the print-on-demand partner. Every stage makes one attempt per open row and
//! scan, and every failure is a bounded code on the row; nothing a partner wrote is ever stored.
//!
//! Run one scan at a time across all instances: the partner offers no idempotency key, so a second
//! scan could create a second paid order there. The schedule holds a lock for it.

mod delivery;
pub mod findings;
mod generation;
pub mod jobs;
pub mod pdf;
mod print_image;
mod sftp;
pub mod shipping;
mod split;
pub mod spod;
pub mod webhook;

use std::collections::HashMap;

use crate::models::{Order, OrderItem};
use crate::support::catalog::{self, SpodProduct, VariantRef};
use crate::support::logging::error_details;

/// One scan of the whole pipeline.
pub async fn run() -> laravel::Result<()> {
    split::run().await?;
    generation::run().await?;
    delivery::run().await?;
    spod::submit().await
}

/// A paid order as production reads it: the snapshot the order took, plus the two things that
/// follow today's master data, the supplier a line is routed to and the partner's product ids.
pub struct ProductionOrder {
    pub order: Order,
    pub items: Vec<ProductionItem>,
}

pub struct ProductionItem {
    pub line: OrderItem,
    /// The print image on the default disk.
    pub image_path: String,
    pub supplier_id: Option<i64>,
    pub spod_product: Option<SpodProduct>,
    /// Today's composed variant name, the other side of the SPOD name tripwire.
    pub catalog_variant_name: Option<String>,
}

/// Why an order could not be read, as every stage records it. "Could not look" is never mistaken
/// for "there is nothing".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceError {
    NotFound,
    Invalid,
    Unavailable,
}

impl SourceError {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotFound => "SOURCE_NOT_FOUND",
            Self::Invalid => "SOURCE_INVALID",
            Self::Unavailable => "SOURCE_UNAVAILABLE",
        }
    }
}

impl ProductionOrder {
    pub async fn load(order_id: i64) -> Result<Self, SourceError> {
        match Self::read(order_id).await {
            Ok(Some(order)) if order.items.is_empty() => Err(SourceError::Invalid),
            Ok(Some(order)) => Ok(order),
            Ok(None) => Err(SourceError::NotFound),
            Err(error) => {
                tracing::error!(
                    order_id,
                    error = error_details(&error),
                    "Production could not read the order"
                );
                Err(SourceError::Unavailable)
            }
        }
    }

    /// The lines of one supplier, in order; their 1-based place here is their job position.
    pub fn share(&self, supplier_id: i64) -> Vec<&ProductionItem> {
        self.items
            .iter()
            .filter(|item| item.supplier_id == Some(supplier_id))
            .collect()
    }

    /// The suppliers the lines go to today, in the order they first appear; `None` while a line
    /// goes to none.
    pub fn supplier_ids(&self) -> Option<Vec<i64>> {
        Some(split::shares_by_supplier(self)?.into_iter().map(|(id, _)| id).collect())
    }

    async fn read(order_id: i64) -> laravel::Result<Option<Self>> {
        let Some(order) = Order::find(order_id).await? else {
            return Ok(None);
        };
        let lines = OrderItem::query()
            .filter(OrderItem::order_id.eq(order_id))
            .order_by(OrderItem::position)
            .with(OrderItem::print_image)
            .get()
            .await?;
        let refs: Vec<VariantRef> = lines
            .iter()
            .map(|line| VariantRef::new(line.article_type, line.variant_id))
            .collect();
        let catalog: HashMap<_, _> = catalog::find(&refs).await?;

        let items = lines
            .into_iter()
            .map(|line| {
                let current = catalog.get(&VariantRef::new(line.article_type, line.variant_id));
                ProductionItem {
                    image_path: line.print_image.path(),
                    supplier_id: current.and_then(|variant| variant.supplier_id),
                    spod_product: current.and_then(|variant| variant.spod_product),
                    catalog_variant_name: current.map(|variant| variant.variant_name.clone()),
                    line,
                }
            })
            .collect();

        Ok(Some(Self { order, items }))
    }
}
