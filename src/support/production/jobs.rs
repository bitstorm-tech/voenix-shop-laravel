use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{
    CreateState, PackingLine, ProductionChannel, ProductionJob, RemoteState, ShippingCarrier, Supplier,
};

/// The shipped list is recent history: the 100 latest, no paging.
const SHIPPED_PAGE_SIZE: u64 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum JobStatus {
    #[default]
    Open,
    Shipped,
}

/// What a supplier sees of one of its jobs. The type is the data minimization: no e-mail address,
/// phone, price, or token can appear, because there is no field for one.
#[derive(Clone, Debug, Serialize)]
pub struct JobView {
    pub job_id: i64,
    pub order_id: i64,
    /// The `Europe/Berlin` date the PDF prints, `YYYY-MM-DD`.
    pub order_date: String,
    pub customer_first_name: String,
    pub customer_last_name: String,
    pub shipping_street: String,
    pub shipping_house_number: String,
    pub shipping_postal_code: String,
    pub shipping_city: String,
    pub shipping_country: String,
    pub items: Vec<PackingLine>,
    pub pdf_available: bool,
    pub shipped_at: Option<Timestamp>,
    pub shipping_carrier: Option<ShippingCarrier>,
    pub tracking_number: Option<String>,
}

/// Everything a supplier sees, plus whose job it is, its channel, and where it is stuck.
#[derive(Clone, Debug, Serialize)]
pub struct AdminJobView {
    #[serde(flatten)]
    pub job: JobView,
    pub supplier: SupplierName,
    pub fulfillment_channel: ProductionChannel,
    pub generation_attempt_count: i32,
    pub last_generation_error_code: Option<String>,
    pub external_reference: Option<String>,
    pub remote_state: Option<RemoteState>,
    /// `None` before the first SPOD attempt and on an SFTP job.
    pub create_state: Option<CreateState>,
    pub spod_error_code: Option<String>,
    pub shipped_by_user_id: Option<i64>,
    pub shipped_by_channel: Option<ProductionChannel>,
    pub shipping_carrier_reported: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SupplierName {
    pub id: i64,
    pub name: String,
}

/// One page of a supplier's jobs. The scope is a `WHERE`, so a foreign job never leaves the
/// database.
pub async fn of_supplier(supplier_id: i64, status: JobStatus) -> laravel::Result<Vec<JobView>> {
    listed(Some(supplier_id), status)
        .await?
        .into_iter()
        .map(|job| job_view(&job))
        .collect()
}

pub async fn of_all(supplier_id: Option<i64>, status: JobStatus) -> laravel::Result<Vec<AdminJobView>> {
    listed(supplier_id, status)
        .await?
        .into_iter()
        .map(|job| {
            let spod = job.production_spod_order.as_ref();
            Ok(AdminJobView {
                job: job_view(&job)?,
                supplier: SupplierName {
                    id: job.supplier_id,
                    name: job.supplier.name.clone(),
                },
                fulfillment_channel: job.fulfillment_channel,
                generation_attempt_count: job.generation_attempt_count,
                last_generation_error_code: job.last_generation_error_code.clone(),
                external_reference: spod.and_then(|order| order.external_reference.clone()),
                remote_state: spod.and_then(|order| order.remote_state),
                create_state: spod.map(|order| order.create_state),
                spod_error_code: spod.and_then(|order| order.last_error_code.clone()),
                shipped_by_user_id: job.shipped_by_user_id,
                shipped_by_channel: job.shipped_by_channel,
                shipping_carrier_reported: job.shipping_carrier_reported.clone(),
            })
        })
        .collect()
}

/// `OPEN` is everything not shipped, oldest first and uncapped: a job nobody sees is a job nobody
/// repairs. `SHIPPED` is newest first (two jobs shipped in one transaction share a timestamp).
async fn listed(supplier_id: Option<i64>, status: JobStatus) -> laravel::Result<Vec<ProductionJob>> {
    let mut query = ProductionJob::query()
        .with(ProductionJob::order)
        .with(ProductionJob::supplier)
        .with(ProductionJob::production_job_items)
        .with(ProductionJob::production_spod_order);
    if let Some(supplier_id) = supplier_id {
        query = query.filter(ProductionJob::supplier_id.eq(supplier_id));
    }
    let query = match status {
        JobStatus::Open => query
            .filter(ProductionJob::shipped_at.is_null() & ProductionJob::is_active())
            .order_by(ProductionJob::id),
        JobStatus::Shipped => query
            .filter(ProductionJob::shipped_at.is_not_null())
            .order_by(ProductionJob::shipped_at.desc())
            .order_by(ProductionJob::id.desc())
            .limit(SHIPPED_PAGE_SIZE),
    };

    query.get().await
}

fn job_view(job: &ProductionJob) -> laravel::Result<JobView> {
    let order = &job.order;
    let address = &order.shipping_address;
    let mut items: Vec<_> = job.production_job_items.iter().collect();
    items.sort_by_key(|item| item.position);

    Ok(JobView {
        job_id: job.id,
        order_id: order.id,
        order_date: order.created_at.in_tz("Europe/Berlin")?.format("%Y-%m-%d").to_string(),
        customer_first_name: address.first_name.clone(),
        customer_last_name: address.last_name.clone(),
        shipping_street: address.street.clone(),
        shipping_house_number: address.house_number.clone(),
        shipping_postal_code: address.postal_code.clone(),
        shipping_city: address.city.clone(),
        shipping_country: address.country.clone(),
        items: items.into_iter().map(PackingLine::from).collect(),
        pdf_available: job.generated_at.is_some(),
        shipped_at: job.shipped_at,
        shipping_carrier: job.shipping_carrier,
        tracking_number: job.tracking_number.clone(),
    })
}

/// Only the suppliers' names, for the admin filter.
pub async fn supplier_names() -> laravel::Result<Vec<SupplierName>> {
    Ok(Supplier::query()
        .order_by(Supplier::name)
        .order_by(Supplier::id)
        .get()
        .await?
        .into_iter()
        .map(|supplier| SupplierName {
            id: supplier.id,
            name: supplier.name,
        })
        .collect())
}
