use std::collections::HashMap;

use laravel::db;
use laravel::model::update;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::mail::ShippingNotification;
use crate::models::{
    ActorType, MailKind, Order, OrderEvent, OrderEventKind, OutboxMail, PackingLine, ProductionChannel, ProductionJob,
    ProductionJobItem, ProductionRequest, ShippingCarrier,
};

/// Who reported a package sent: a supplier login (scoped to its supplier), an admin, or the
/// partner's channel.
#[derive(Clone, Copy, Debug)]
pub enum Reporter {
    Supplier { user_id: i64, supplier_id: i64 },
    Admin { user_id: i64 },
    Spod,
}

/// What is known about one package: nothing, a carrier, a number, or both. A channel's verbatim
/// carrier name is kept beside the bounded one; a human reports none.
#[derive(Clone, Debug, Default)]
pub struct Shipment {
    pub carrier: Option<ShippingCarrier>,
    pub tracking_number: Option<String>,
    pub reported_carrier_name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipOutcome {
    Shipped,
    NotFound,
    AlreadyShipped,
    NotReady,
}

/// The one ship path of every reporter. The guarded update is the whole rule: the job exists, is
/// not shipped, belongs to the supplier's scope, and is prepared (a human ship only; the partner's
/// shipment proves its order exists, and marks the job prepared). Two concurrent ships end as one
/// shipment and one mail. The job, its `JOB_SHIPPED` event, and the customer's mail commit
/// together or not at all.
pub async fn ship(job_id: i64, reporter: Reporter, shipment: &Shipment) -> laravel::Result<ShipOutcome> {
    let mut guard = ProductionJob::id.eq(job_id) & ProductionJob::shipped_at.is_null();
    if let Reporter::Supplier { supplier_id, .. } = reporter {
        guard &= ProductionJob::supplier_id.eq(supplier_id);
    }
    if !matches!(reporter, Reporter::Spod) {
        guard &= ProductionJob::prepared_at.is_not_null();
    }
    let (actor, actor_id) = match reporter {
        Reporter::Supplier { user_id, .. } => (ActorType::Supplier, Some(user_id)),
        Reporter::Admin { user_id } => (ActorType::Admin, Some(user_id)),
        Reporter::Spod => (ActorType::Channel, None),
    };

    db::transaction(async |_| {
        if matches!(reporter, Reporter::Spod) {
            update!(ProductionJob::query().filter(
                ProductionJob::id.eq(job_id) & ProductionJob::prepared_at.is_null() & ProductionJob::shipped_at.is_null()
            ) {
                prepared_at: laravel::now()
            })
            .await?;
        }
        let shipped = update!(ProductionJob::query().filter(guard) {
            shipped_at: laravel::now(),
            shipped_by_user_id: actor_id,
            shipped_by_channel: matches!(reporter, Reporter::Spod).then_some(ProductionChannel::Spod),
            shipping_carrier: shipment.carrier,
            shipping_carrier_reported: shipment.reported_carrier_name.clone(),
            tracking_number: shipment.tracking_number.clone(),
        })
        .await?;
        if shipped == 0 {
            return refusal(job_id, reporter).await;
        }
        let job = ProductionJob::find_or_fail(job_id).await?;
        let order = Order::find_or_fail(job.order_id).await?;
        let items = ProductionJobItem::query()
            .filter(ProductionJobItem::production_job_id.eq(job_id))
            .order_by(ProductionJobItem::position)
            .get()
            .await?;
        OrderEvent::record(
            order.id,
            OrderEventKind::JobShipped {
                actor,
                actor_id,
                job_id,
                carrier: shipment.carrier,
            },
        )
        .await?;
        let notification = ShippingNotification {
                order_id: order.id,
                first_name: order.shipping_address.first_name.clone(),
                items: items.iter().map(PackingLine::from).collect(),
                carrier_name: shipment
                    .carrier
                    .and_then(ShippingCarrier::display_name)
                    .map(str::to_owned),
                tracking_number: shipment.tracking_number.clone(),
                tracking_url: shipment
                    .carrier
                    .and_then(|carrier| carrier.tracking_url(shipment.tracking_number.as_deref())),
                url: laravel::url::to(&format!("/order/{}", order.access_token)),
        };
        OutboxMail::enqueue(
            MailKind::ShippingNotification,
            [(order.email.as_str(), order.shipping_address.first_name.as_str())],
            Some(order.id),
            notification,
        )
        .await?;

        Ok(ShipOutcome::Shipped)
    })
    .await
}

/// Why nothing was shipped, read back in the ship's own transaction.
async fn refusal(job_id: i64, reporter: Reporter) -> laravel::Result<ShipOutcome> {
    let job = ProductionJob::find(job_id).await?.filter(|job| match reporter {
        Reporter::Supplier { supplier_id, .. } => job.supplier_id == supplier_id,
        _ => true,
    });

    Ok(match job {
        None => ShipOutcome::NotFound,
        Some(job) if job.shipped_at.is_some() => ShipOutcome::AlreadyShipped,
        Some(_) => ShipOutcome::NotReady,
    })
}

/// How far a paid order has left its suppliers: `OPEN` before any package (also before the
/// split), `PARTIALLY_SHIPPED`, then `SHIPPED` once every job is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ShippingStatus {
    Open,
    PartiallyShipped,
    Shipped,
}

/// One package as a customer sees it: the shop's carrier name and its own tracking link, never a
/// partner's text.
#[derive(Clone, Debug, Serialize)]
pub struct CustomerShipment {
    pub shipped_at: Timestamp,
    pub carrier_name: Option<&'static str>,
    pub tracking_number: Option<String>,
    pub tracking_url: Option<String>,
}

/// The shipping status and packages of every paid order among `order_ids`; an order production was
/// never asked for (unpaid, cancelled) is not in the map.
pub async fn of_orders(order_ids: &[i64]) -> laravel::Result<HashMap<i64, (ShippingStatus, Vec<CustomerShipment>)>> {
    if order_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let requested = ProductionRequest::query()
        .filter(ProductionRequest::order_id.is_in(order_ids.to_vec()))
        .get()
        .await?;
    let jobs = ProductionJob::query()
        .filter(ProductionJob::order_id.is_in(order_ids.to_vec()))
        .order_by(ProductionJob::shipped_at)
        .order_by(ProductionJob::id)
        .get()
        .await?;

    Ok(requested
        .into_iter()
        .map(|request| {
            let own: Vec<&ProductionJob> = jobs.iter().filter(|job| job.order_id == request.order_id).collect();
            let shipments: Vec<CustomerShipment> = own
                .iter()
                .filter_map(|job| {
                    Some(CustomerShipment {
                        shipped_at: job.shipped_at?,
                        carrier_name: job.shipping_carrier.and_then(ShippingCarrier::display_name),
                        tracking_number: job.tracking_number.clone(),
                        tracking_url: job
                            .shipping_carrier
                            .and_then(|carrier| carrier.tracking_url(job.tracking_number.as_deref())),
                    })
                })
                .collect();
            let status = match shipments.len() {
                0 => ShippingStatus::Open,
                shipped if shipped == own.len() => ShippingStatus::Shipped,
                _ => ShippingStatus::PartiallyShipped,
            };

            (request.order_id, (status, shipments))
        })
        .collect())
}

/// How many paid, not cancelled orders are not fully shipped: a request not split yet, or one
/// with a job that has not been sent. "Fully shipped" is derived from the jobs, never stored.
pub async fn unshipped_order_count() -> laravel::Result<u64> {
    let jobs = db::table("production_jobs")
        .filter(db::col("production_jobs.order_id").eq(db::col("production_requests.order_id")));

    ProductionRequest::query()
        .filter(ProductionRequest::cancelled_at.is_null())
        .filter(!db::exists(jobs.clone()) | db::exists(jobs.filter(db::col("production_jobs.shipped_at").is_null())))
        .count()
        .await
}

impl Reporter {
    /// The user's standing towards a job: an admin works every job, a supplier login only its
    /// supplier's. `None` reads like an unknown job, never like someone else's.
    pub fn of(user: &crate::models::User, job: &ProductionJob) -> Option<Self> {
        if user.is_admin {
            return Some(Self::Admin { user_id: user.id });
        }

        user.supplier_id
            .filter(|supplier_id| *supplier_id == job.supplier_id)
            .map(|supplier_id| Self::Supplier {
                user_id: user.id,
                supplier_id,
            })
    }
}
