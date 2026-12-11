//! The print-on-demand channel: every SPOD job is turned into a confirmed order at the partner.
//! Upload the designs, create the order as `NEW`, store its id in a transaction of its own, read its
//! state, confirm it while it is `NEW`. The partner has no idempotency key, so this order of steps
//! is the design: a stored id is never created twice, and an outcome nobody knows is counted.

use std::collections::HashMap;

use laravel::db::{self, values};
use laravel::model::update;

use super::print_image::{self, MAX_EDGE_PIXELS, MinimumPixels};
use super::{ProductionItem, ProductionOrder};
use crate::config::services::Operations;
use crate::mail::{SpodAlertReason, SpodOpsAlert};
use crate::models::{
    CreateState, MailKind, OrderEvent, OrderEventKind, OutboxMail, ProductionChannel, ProductionDestination,
    ProductionJob, ProductionJobItem, ProductionSpodDesign, ProductionSpodOrder, RemoteState,
};
use crate::support::catalog::SpodProduct;
use crate::support::logging::error_details;
use crate::support::spod::client::{
    Configuration, ConfigurationImage, OneTimeItem, OrderAddress, OrderRequest, OrderShipping, Price, ProductType,
    QuantityItem, SpodApi, SpodError,
};

/// The codes no further scan heals: each waits for a person fixing master data or refunding an
/// order the partner will not produce. A job holding one is not scanned again, and the first one
/// alerts the operator.
pub const PERMANENT_FAILURES: [&str; 6] = [
    "ORDER_CREATE_REJECTED",
    "PLACEMENT_UNAVAILABLE",
    "PHONE_MISSING",
    "ITEM_WITHOUT_SPOD_PRODUCT",
    "SPOD_MAPPING_CHANGED",
    "ITEM_SET_CHANGED",
];

/// One automatic re-create is allowed; the second ambiguity quarantines the job.
const MAX_AMBIGUOUS_CREATES: i32 = 2;

/// Prepares every open SPOD job, one attempt per job and scan. Left out on purpose: a quarantined
/// job (no call until a person looked), a cancelled one (it never leaves that state), one holding
/// a permanent code, so a rejected job stops spending the partner's rate limit, and one whose
/// order was cancelled.
pub async fn submit() -> laravel::Result<()> {
    if laravel::config()
        .section::<crate::config::services::Spod>()
        .webhook_secret()
        .is_none()
    {
        tracing::error!("SPOD jobs wait: PRODUCTION_SPOD_WEBHOOK_SECRET is not configured");
        return Ok(());
    }
    let jobs = ProductionJob::query()
        .filter(
            ProductionJob::fulfillment_channel.eq(ProductionChannel::Spod)
                & ProductionJob::prepared_at.is_null()
                & ProductionJob::shipped_at.is_null()
                & ProductionJob::is_active(),
        )
        .order_by(ProductionJob::id)
        .get()
        .await?;
    let mut remote: HashMap<i64, ProductionSpodOrder> = ProductionSpodOrder::query()
        .filter(ProductionSpodOrder::production_job_id.is_in(jobs.iter().map(|job| job.id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .map(|order| (order.production_job_id, order))
        .collect();

    for job in jobs {
        let stored = remote.remove(&job.id);
        if stored.as_ref().is_some_and(|order| !is_scanned(order)) {
            continue;
        }
        if !start_attempt(job.id).await? {
            continue;
        }
        let external_reference = stored.and_then(|order| order.external_reference);
        if let Err(error) = prepare(&job, external_reference).await {
            tracing::error!(
                job_id = job.id,
                error = error_details(&error),
                "SPOD job submission failed unexpectedly"
            );
            record_failure(job.id, "SUBMISSION_FAILED").await?;
        }
    }

    Ok(())
}

fn is_scanned(order: &ProductionSpodOrder) -> bool {
    order.create_state != CreateState::OutcomeUnknown
        && order.remote_state != Some(RemoteState::Cancelled)
        && !order
            .last_error_code
            .as_deref()
            .is_some_and(|code| PERMANENT_FAILURES.contains(&code))
}

async fn prepare(job: &ProductionJob, external_reference: Option<String>) -> laravel::Result<()> {
    let order = match ProductionOrder::load(job.order_id).await {
        Ok(order) => order,
        Err(error) => return record_failure(job.id, error.code()).await,
    };
    let api = match destination(job.supplier_id).await? {
        Ok(api) => api,
        Err(code) => return record_failure(job.id, code).await,
    };
    let lines = match lines(job, &order).await? {
        Ok(lines) => lines,
        Err(code) => return record_failure(job.id, code).await,
    };
    // A stored id is the crash recovery: re-enter at the confirmation, never create twice.
    let external_reference = match external_reference {
        Some(reference) => reference,
        None => match create(job, &order, &api, &lines).await? {
            Some(reference) => reference,
            None => return Ok(()),
        },
    };

    confirm(job, &api, &external_reference).await
}

/// The enabled SPOD destination of the supplier; at most one is enabled.
async fn destination(supplier_id: i64) -> laravel::Result<Result<SpodApi, &'static str>> {
    let destinations = ProductionDestination::query()
        .filter(
            ProductionDestination::supplier_id.eq(supplier_id)
                & ProductionDestination::channel.eq(ProductionChannel::Spod),
        )
        .order_by(ProductionDestination::id)
        .get()
        .await?;
    if destinations.is_empty() {
        return Ok(Err("DESTINATION_MISSING"));
    }
    let Some(enabled) = destinations.iter().find(|destination| destination.enabled) else {
        return Ok(Err("DESTINATION_DISABLED"));
    };
    let environment = enabled
        .environment
        .ok_or_else(|| laravel::Error::msg("a Spreadconnect destination without an environment"))?;

    Ok(Ok(SpodApi::of(enabled, environment)))
}

/// One line of the job with its job position, the partner's product, and its placement.
struct SpodLine<'a> {
    position: i32,
    item: &'a ProductionItem,
    product: SpodProduct,
    hotspot: String,
}

/// The job's lines, or the code why not. Today's share must be exactly the split's set, each line
/// must carry today's partner ids, today's variant name must equal the snapshot (a remapped colour
/// or size would print the wrong product), and the line must carry the placement it was ordered
/// with, never a fallback.
async fn lines<'a>(
    job: &ProductionJob,
    order: &'a ProductionOrder,
) -> laravel::Result<Result<Vec<SpodLine<'a>>, &'static str>> {
    let snapshot: HashMap<i32, String> = ProductionJobItem::query()
        .filter(ProductionJobItem::production_job_id.eq(job.id))
        .get()
        .await?
        .into_iter()
        .map(|item| (item.position, item.variant_name))
        .collect();
    let share = order.share(job.supplier_id);
    if share.is_empty()
        || share.len() != snapshot.len()
        || (1..=share.len() as i32).any(|position| !snapshot.contains_key(&position))
    {
        return Ok(Err("ITEM_SET_CHANGED"));
    }

    let mut lines = Vec::new();
    for (index, item) in share.into_iter().enumerate() {
        let position = index as i32 + 1;
        let Some(product) = item.spod_product else {
            return Ok(Err("ITEM_WITHOUT_SPOD_PRODUCT"));
        };
        if snapshot.get(&position) != item.catalog_variant_name.as_ref() {
            return Ok(Err("SPOD_MAPPING_CHANGED"));
        }
        let Some(hotspot) = item.line.spod_hotspot.clone() else {
            return Ok(Err("PLACEMENT_UNAVAILABLE"));
        };
        lines.push(SpodLine {
            position,
            item,
            product,
            hotspot,
        });
    }

    Ok(Ok(lines))
}

/// Creates the order once: a stated refusal holds the job, an outcome nobody knows is counted.
async fn create(
    job: &ProductionJob,
    order: &ProductionOrder,
    api: &SpodApi,
    lines: &[SpodLine<'_>],
) -> laravel::Result<Option<String>> {
    let phone = order.order.phone.as_deref().map(str::trim).unwrap_or_default();
    if phone.is_empty() {
        record_failure(job.id, "PHONE_MISSING").await?;
        return Ok(None);
    }
    let designs = match upload_designs(job, api, lines).await? {
        Ok(designs) => designs,
        Err(code) => {
            record_failure(job.id, code).await?;
            return Ok(None);
        }
    };

    if is_stopped(job.id).await? {
        tracing::info!(
            job_id = job.id,
            "SPOD job submission stopped before create: order cancelled"
        );
        return Ok(None);
    }
    match api.create_order(&request(job, order, lines, &designs, phone)).await {
        Ok(reference) => {
            if !record_created_order(job.id, &reference).await? {
                tracing::error!(job_id = job.id, "The created SPOD order id could not be stored");
                record_failure(job.id, "ORDER_ID_NOT_STORED").await?;
                return Ok(None);
            }
            Ok(Some(reference))
        }
        Err(error) if error.is_ambiguous() => {
            record_ambiguous_create(job.id, error).await?;
            Ok(None)
        }
        Err(SpodError::Refused) => {
            record_failure(job.id, "ORDER_CREATE_REJECTED").await?;
            Ok(None)
        }
        Err(error) => {
            record_failure(job.id, error.code()).await?;
            Ok(None)
        }
    }
}

/// The design id of every position, uploading what no earlier scan did, one upload per distinct
/// print image. What was uploaded is recorded even when a later upload fails.
async fn upload_designs(
    job: &ProductionJob,
    api: &SpodApi,
    lines: &[SpodLine<'_>],
) -> laravel::Result<Result<HashMap<i32, String>, &'static str>> {
    let mut designs: HashMap<i32, String> = ProductionSpodDesign::query()
        .filter(ProductionSpodDesign::production_job_id.eq(job.id))
        .get()
        .await?
        .into_iter()
        .map(|design| (design.position, design.design_id))
        .collect();
    let mut pending: Vec<(&str, Vec<&SpodLine<'_>>)> = Vec::new();
    for line in lines.iter().filter(|line| !designs.contains_key(&line.position)) {
        match pending.iter_mut().find(|(path, _)| *path == line.item.image_path) {
            Some((_, group)) => group.push(line),
            None => pending.push((&line.item.image_path, vec![line])),
        }
    }

    let mut product_types = HashMap::new();
    let mut failure = None;
    let mut uploaded = Vec::new();
    for (path, group) in pending {
        let minimum = minimum_pixels(api, &group, &mut product_types).await;
        let png = match print_image::png(path, minimum).await? {
            Ok(png) => png,
            Err(code) => {
                failure = Some(code);
                break;
            }
        };
        let file_name = format!("{}-{}.png", job.spod_reference(), group[0].position);
        match api.upload_design(&file_name, png).await {
            Ok(design_id) => {
                for line in group {
                    designs.insert(line.position, design_id.clone());
                    uploaded.push(values! {
                        production_job_id: job.id,
                        position: line.position,
                        design_id: design_id.clone(),
                    });
                }
            }
            Err(error) => {
                failure = Some(error.code());
                break;
            }
        }
    }
    if !uploaded.is_empty() {
        db::table("production_spod_designs").insert_or_ignore(uploaded).await?;
    }

    Ok(failure.map_or(Ok(designs), Err))
}

/// The pixels a group's large-format or high-DPI products need, when that is more than the
/// standard cap. Best effort: a product type the partner does not describe counts as standard.
async fn minimum_pixels(
    api: &SpodApi,
    group: &[&SpodLine<'_>],
    cache: &mut HashMap<i64, Option<ProductType>>,
) -> Option<MinimumPixels> {
    let mut needed = MinimumPixels::default();
    for line in group {
        let id = line.product.product_type_id;
        if let std::collections::hash_map::Entry::Vacant(entry) = cache.entry(id) {
            entry.insert(api.product_type(id).await.ok());
        }
        if let Some(required) = cache[&id]
            .as_ref()
            .and_then(|product_type| minimum_pixels_of(product_type, &line.hotspot))
        {
            needed.width = needed.width.max(required.width);
            needed.height = needed.height.max(required.height);
        }
    }

    (needed.width.max(needed.height) > MAX_EDGE_PIXELS).then_some(needed)
}

/// The print area of the hotspot's side at the product type's highest DPI, plus 2 % for rounding.
fn minimum_pixels_of(product_type: &ProductType, hotspot: &str) -> Option<MinimumPixels> {
    let side = view_of_hotspot(hotspot);
    let area = product_type
        .print_areas
        .iter()
        .find(|area| area.view.eq_ignore_ascii_case(side))
        .or(product_type.print_areas.first())?;
    let inches = |inch: Option<f64>, mm: Option<f64>| {
        inch.filter(|value| *value > 0.0)
            .or(mm.filter(|value| *value > 0.0).map(|mm| mm / 25.4))
    };
    let width = inches(area.width_inch, area.width_mm)?;
    let height = inches(area.height_inch, area.height_mm)?;
    let dpi = product_type
        .print_type
        .iter()
        .filter_map(|print| print.dpi)
        .filter(|dpi| dpi.is_finite() && *dpi > 0.0)
        .fold(0.0, f64::max);
    if dpi <= 0.0 {
        return None;
    }
    let pixels = |inches: f64| (inches * dpi * 1.02).ceil() as u32;
    let required = MinimumPixels {
        width: pixels(width),
        height: pixels(height),
    };

    (required.width.max(required.height) > MAX_EDGE_PIXELS).then_some(required)
}

/// The side of the garment (`FRONT`, `BACK`, `LEFT`, `RIGHT`) a hotspot sits on.
pub fn view_of_hotspot(hotspot: &str) -> &'static str {
    match hotspot {
        "LEFT" => "LEFT",
        "RIGHT" => "RIGHT",
        "BACK_COLLAR" => "BACK",
        _ if hotspot.ends_with("_BACK") => "BACK",
        _ => "FRONT",
    }
}

/// The order the job becomes: one one-time item per product type, design, placement and unit
/// price, with a quantity line per size and colour, priced at what the customer paid per piece.
fn request(
    job: &ProductionJob,
    order: &ProductionOrder,
    lines: &[SpodLine<'_>],
    designs: &HashMap<i32, String>,
    phone: &str,
) -> OrderRequest {
    let mut items: Vec<((i64, String, String, i64), OneTimeItem)> = Vec::new();
    for line in lines {
        let design_id = designs.get(&line.position).cloned().unwrap_or_default();
        let unit_price_cents = line.item.line.price_cents + line.item.line.prompt_price_cents;
        let key = (
            line.product.product_type_id,
            design_id.clone(),
            line.hotspot.clone(),
            unit_price_cents,
        );
        let quantity = QuantityItem {
            quantity: line.item.line.quantity,
            size_id: line.product.size_id,
            appearance_id: line.product.appearance_id,
        };
        match items.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, item)) => item.quantity_items.push(quantity),
            None => items.push((
                key,
                OneTimeItem {
                    product_type_id: line.product.product_type_id,
                    quantity_items: vec![quantity],
                    configurations: vec![Configuration {
                        image: ConfigurationImage { design_id },
                        view: view_of_hotspot(&line.hotspot).to_owned(),
                        hotspot: line.hotspot.clone(),
                    }],
                    customer_price_per_item: Price {
                        amount: unit_price_cents as f64 / 100.0,
                        currency: "EUR",
                    },
                },
            )),
        }
    }
    let address = &order.order.shipping_address;
    let house_number = address.house_number.trim();

    OrderRequest {
        external_order_reference: job.spod_reference(),
        email: order.order.email.clone(),
        phone: phone.to_owned(),
        shipping: OrderShipping {
            address: OrderAddress {
                first_name: address.first_name.clone(),
                last_name: address.last_name.clone(),
                street: if house_number.is_empty() {
                    address.street.clone()
                } else {
                    format!("{} {house_number}", address.street)
                },
                city: address.city.clone(),
                country: address.country.clone(),
                zip_code: address.postal_code.clone(),
            },
        },
        one_time_items: items.into_iter().map(|(_, item)| item).collect(),
    }
}

/// Reads the state first and confirms only a `NEW` order; `CONFIRMED` is the crash recovery.
async fn confirm(job: &ProductionJob, api: &SpodApi, external_reference: &str) -> laravel::Result<()> {
    match api.order_state(external_reference).await.as_deref() {
        Ok("NEW") => {
            if is_stopped(job.id).await? {
                tracing::info!(job_id = job.id, "SPOD job confirmation skipped: order cancelled");
                return Ok(());
            }
            if let Err(error) = api.confirm_order(external_reference).await {
                let code = match error {
                    SpodError::Refused => "ORDER_CONFIRM_FAILED",
                    error => error.code(),
                };
                return record_failure(job.id, code).await;
            }
        }
        Ok("CONFIRMED") => {}
        Ok(_) => return record_failure(job.id, "ORDER_STATE_UNEXPECTED").await,
        Err(error) => return record_failure(job.id, error.code()).await,
    }

    db::transaction(async |_| {
        update!(ProductionSpodOrder::query().filter(ProductionSpodOrder::production_job_id.eq(job.id)) {
            confirmed_at: laravel::now(),
            remote_state: RemoteState::Confirmed,
            last_error_code: None::<String>,
        })
        .await?;
        update!(ProductionJob::query().filter(ProductionJob::id.eq(job.id) & ProductionJob::prepared_at.is_null()) {
            prepared_at: laravel::now()
        })
        .await?;

        Ok(())
    })
    .await?;
    tracing::info!(job_id = job.id, "SPOD job prepared");

    Ok(())
}

/// Creates the job's order row on its first attempt and counts the attempt, only while the job
/// is unprepared and its order not cancelled; answers whether the attempt started.
async fn start_attempt(job_id: i64) -> laravel::Result<bool> {
    let startable = ProductionJob::query()
        .filter(ProductionJob::id.eq(job_id) & ProductionJob::prepared_at.is_null() & ProductionJob::is_active())
        .count()
        .await?;
    if startable == 0 {
        return Ok(false);
    }
    db::table("production_spod_orders")
        .insert_or_ignore(values! { production_job_id: job_id })
        .await?;
    update!(ProductionSpodOrder::query().filter(ProductionSpodOrder::production_job_id.eq(job_id)) {
        attempt_count += 1
    })
    .await?;

    Ok(true)
}

/// Whether the job's order was cancelled since its attempt started: no partner order is created or
/// confirmed for it then.
async fn is_stopped(job_id: i64) -> laravel::Result<bool> {
    let active = ProductionJob::query()
        .filter(ProductionJob::id.eq(job_id) & ProductionJob::is_active())
        .count()
        .await?;

    Ok(active == 0)
}

/// Records a failed attempt's code. A permanent code alerts the operator once per job until an
/// admin releases it: `blocked_alerted_at` is set under the row lock, so alternating permanent and
/// transient codes never alert twice.
async fn record_failure(job_id: i64, code: &str) -> laravel::Result<()> {
    db::transaction(async |_| {
        let Some(mut order) = ProductionSpodOrder::query()
            .filter(ProductionSpodOrder::production_job_id.eq(job_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(());
        };
        let permanent = PERMANENT_FAILURES.contains(&code);
        let alerts = permanent && order.blocked_alerted_at.is_none();
        if order.last_error_code.as_deref() == Some(code) && !alerts {
            return Ok(());
        }
        update!(order { last_error_code: code }).await?;
        if permanent {
            tracing::error!(job_id, code, "SPOD job submission blocked permanently");
        } else {
            tracing::warn!(job_id, code, "SPOD job submission failed");
        }
        if alerts && alert(job_id, SpodAlertReason::SubmissionBlocked).await? {
            update!(order {
                blocked_alerted_at: laravel::now()
            })
            .await?;
        }

        Ok(())
    })
    .await
}

/// Stores the partner's order id in a transaction of its own, before the confirmation is even
/// tried: a lost id is a lost order. Guarded on `PENDING`, so an id that is ours is never replaced.
async fn record_created_order(job_id: i64, external_reference: &str) -> laravel::Result<bool> {
    let stored = update!(ProductionSpodOrder::query().filter(
        ProductionSpodOrder::production_job_id.eq(job_id) & ProductionSpodOrder::create_state.eq(CreateState::Pending)
    ) {
        external_reference: external_reference,
        create_state: CreateState::Created,
        last_error_code: None::<String>,
    })
    .await?;

    Ok(stored > 0)
}

/// Counts one creation whose outcome nobody knows; the second quarantines the job and alerts.
async fn record_ambiguous_create(job_id: i64, error: SpodError) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut order = ProductionSpodOrder::query()
            .filter(ProductionSpodOrder::production_job_id.eq(job_id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::Error::msg("a submitted SPOD job has no order row"))?;
        let count = order.create_ambiguous_count + 1;
        let quarantined = count >= MAX_AMBIGUOUS_CREATES;
        update!(order {
            create_ambiguous_count: count,
            last_error_code: error.code(),
            create_state: if quarantined {
                CreateState::OutcomeUnknown
            } else {
                order.create_state
            },
        })
        .await?;
        tracing::error!(job_id, count, "SPOD order creation outcome unknown");
        if quarantined {
            alert(job_id, SpodAlertReason::OutcomeUnknown).await?;
        }

        Ok(())
    })
    .await
}

/// Writes a state the partner reported, with its order event and alert, only when it changed: a
/// redelivered event writes and sends nothing.
pub async fn record_remote_state(job_id: i64, state: RemoteState) -> laravel::Result<()> {
    db::transaction(async |_| {
        let changed = update!(ProductionSpodOrder::query().filter(
            ProductionSpodOrder::production_job_id.eq(job_id)
                & (ProductionSpodOrder::remote_state.is_null() | ProductionSpodOrder::remote_state.ne(state))
        ) {
            remote_state: state
        })
        .await?;
        if changed == 0 {
            return Ok(());
        }
        let job = ProductionJob::find_or_fail(job_id).await?;
        OrderEvent::record(job.order_id, OrderEventKind::SpodRemoteStateChanged { job_id, state }).await?;
        let reason = match state {
            RemoteState::Cancelled => SpodAlertReason::Cancelled,
            _ => SpodAlertReason::NeedsAction,
        };

        alert(job_id, reason).await?;

        Ok(())
    })
    .await
}

/// What an admin found in the partner's backoffice for a quarantined job.
#[derive(Clone, Debug)]
pub enum Release {
    NotCreated,
    Created { external_reference: String },
}

/// Releases a quarantined job: `NotCreated` starts the creation over, `Created` adopts the
/// partner's order id for the next scan to confirm. Only a job in `OUTCOME_UNKNOWN` is touched;
/// `false` for any other. An id another job holds fails on the unique index.
pub async fn release(job_id: i64, release: &Release, admin_id: i64) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let quarantined = ProductionSpodOrder::query().filter(
            ProductionSpodOrder::production_job_id.eq(job_id)
                & ProductionSpodOrder::create_state.eq(CreateState::OutcomeUnknown),
        );
        let (released, decision) = match release {
            Release::NotCreated => (
                update!(quarantined {
                    create_state: CreateState::Pending,
                    create_ambiguous_count: 0,
                    last_error_code: None::<String>,
                    blocked_alerted_at: None::<laravel::time::Timestamp>,
                })
                .await?,
                "NOT_CREATED",
            ),
            Release::Created { external_reference } => (
                update!(quarantined {
                    external_reference: external_reference.as_str(),
                    create_state: CreateState::Created,
                    create_ambiguous_count: 0,
                    last_error_code: None::<String>,
                    blocked_alerted_at: None::<laravel::time::Timestamp>,
                })
                .await?,
                "CREATED",
            ),
        };
        if released == 0 {
            return Ok(false);
        }
        let job = ProductionJob::find_or_fail(job_id).await?;
        OrderEvent::record(
            job.order_id,
            OrderEventKind::SpodJobReleased {
                admin_id,
                job_id,
                decision,
            },
        )
        .await?;

        Ok(true)
    })
    .await
}

/// Writes the operations alert to the outbox in the caller's transaction, so it goes out exactly when the write
/// that warrants it commits. Answers whether there was anyone to alert.
async fn alert(job_id: i64, reason: SpodAlertReason) -> laravel::Result<bool> {
    let recipients = laravel::config().section::<Operations>().alert_emails();
    if recipients.is_empty() {
        tracing::error!(
            job_id,
            ?reason,
            "A SPOD job needs an operator, but no alert address is set"
        );
        return Ok(false);
    }
    let job = ProductionJob::find_or_fail(job_id).await?;
    let reference = ProductionSpodOrder::query()
        .filter(ProductionSpodOrder::production_job_id.eq(job_id))
        .first()
        .await?
        .and_then(|order| order.external_reference);

    OutboxMail::enqueue(
        MailKind::SpodOpsAlert,
        &recipients,
        Some(job.order_id),
        SpodOpsAlert::new(job_id, job.order_id, reason, reference.as_deref()),
    )
    .await?;

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::spod::client::{PrintArea, PrintType};

    #[test]
    fn hotspots_name_their_side() {
        assert_eq!(view_of_hotspot("CENTER_BACK"), "BACK");
        assert_eq!(view_of_hotspot("BACK_COLLAR"), "BACK");
        assert_eq!(view_of_hotspot("LEFT"), "LEFT");
        assert_eq!(view_of_hotspot("CHEST_CENTER"), "FRONT");
    }

    #[test]
    fn large_print_areas_need_more_than_the_standard_pixels() {
        let poster = ProductType {
            print_type: vec![PrintType { dpi: Some(200.0) }],
            print_areas: vec![PrintArea {
                view: "front".into(),
                width_mm: Some(600.0),
                height_mm: Some(600.0),
                ..PrintArea::default()
            }],
        };
        let needed = minimum_pixels_of(&poster, "CENTER").unwrap();
        assert_eq!(needed.width, 4819);

        let shirt = ProductType {
            print_areas: vec![PrintArea {
                view: "FRONT".into(),
                width_inch: Some(10.0),
                height_inch: Some(12.0),
                ..PrintArea::default()
            }],
            ..poster
        };
        assert_eq!(minimum_pixels_of(&shirt, "CENTER"), None);
    }
}
