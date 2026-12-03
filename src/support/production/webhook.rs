//! The partner's calls back: one event per shipment, cancellation, or needs-action, and the
//! subscriptions that make the partner call. The webhook URL carries the secret, so it is compared
//! here and leaves this file only towards the partner.

use serde::Serialize;
use serde_json::Value;

use super::shipping::{self, Reporter, ShipOutcome, Shipment};
use super::spod;
use crate::config::services::Spod;
use crate::models::{ProductionChannel, ProductionJob, ProductionSpodOrder, RemoteState, ShippingCarrier};
use crate::support::spod::client::{SpodApi, SpodError, Subscription};

/// The path the partner calls; the configured secret is its last segment.
pub const PATH: &str = "/api/production/webhooks/spod/";
/// The events this shop acts on.
pub const EVENTS: [&str; 3] = ["Shipment.sent", "Order.cancelled", "Order.needs-action"];
/// The width of the columns a reported value is stored in or compared against.
const MAXIMUM_LENGTH: usize = 128;

/// One event the partner reported, reduced to bounded values. The job is named by the partner's
/// order id, this shop's `ORD-{orderId}-JOB-{jobId}` reference, or both.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub external_reference: Option<String>,
    pub shop_reference: Option<String>,
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventKind {
    Shipment {
        carrier: ShippingCarrier,
        reported_carrier_name: Option<String>,
        tracking_number: Option<String>,
    },
    RemoteState(RemoteState),
}

/// The event, or `None` for anything this shop does not act on: an unknown type, a payload naming
/// no order. The caller reads the body as JSON. Fields of the wrong shape count as absent, and the
/// partner's tracking URL is never read: the shop builds its own links.
pub fn parse(payload: &Value) -> Option<Event> {
    let data = &payload["data"];
    let (partner_id, shop_id, kind) = match payload["eventType"].as_str() {
        Some("Shipment.sent") => {
            let shipment = &data["shipment"];
            let reported = text(&shipment["shipping"]["type"]["company"]).unwrap_or_default();
            let reported = reported.trim();
            // shortcut: one parcel per job, so only the first tracking code is kept.
            let tracking_number =
                bounded(text(&shipment["tracking"][0]["code"])).filter(|number| !number.chars().any(char::is_control));
            (
                &shipment["orderId"],
                &shipment["externalOrderReference"],
                EventKind::Shipment {
                    carrier: ShippingCarrier::of_reported_name(reported),
                    reported_carrier_name: (!reported.is_empty())
                        .then(|| reported.chars().take(MAXIMUM_LENGTH).collect()),
                    tracking_number,
                },
            )
        }
        Some(event @ ("Order.cancelled" | "Order.needs-action")) => (
            &data["order"]["id"],
            &data["order"]["externalOrderReference"],
            EventKind::RemoteState(if event == "Order.cancelled" {
                RemoteState::Cancelled
            } else {
                RemoteState::NeedsAction
            }),
        ),
        _ => {
            tracing::warn!("Ignored SPOD webhook with unsupported event type");
            return None;
        }
    };
    let external_reference = bounded(text(partner_id));
    let shop_reference = bounded(text(shop_id));
    if external_reference.is_none() && shop_reference.is_none() {
        tracing::warn!("Ignored SPOD webhook without an order reference");
        return None;
    }

    Some(Event {
        external_reference,
        shop_reference,
        kind,
    })
}

/// The partner writes ids as numbers in some fields and as strings in others.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// Trimmed, non-empty, and within the column width.
fn bounded(value: Option<String>) -> Option<String> {
    let value = value?;
    let trimmed = value.trim();
    (!trimmed.is_empty() && trimmed.chars().count() <= MAXIMUM_LENGTH).then(|| trimmed.to_owned())
}

/// Applies one event to the job it names. Every outcome is silent towards the partner; a shipment
/// goes through the same guarded ship a person uses, and a refused one is an error in the log,
/// since nothing will redeliver it.
pub async fn handle(event: Event) -> laravel::Result<()> {
    let Some(job_id) = job_of(&event).await? else {
        tracing::warn!("A SPOD webhook event named no production job of this shop");
        return Ok(());
    };
    match event.kind {
        EventKind::RemoteState(state) => {
            tracing::warn!(job_id, ?state, "SPOD reported a remote order state change");
            spod::record_remote_state(job_id, state).await
        }
        EventKind::Shipment {
            carrier,
            reported_carrier_name,
            tracking_number,
        } => {
            let shipment = Shipment {
                carrier: Some(carrier),
                tracking_number,
                reported_carrier_name,
            };
            match shipping::ship(job_id, Reporter::Spod, &shipment).await? {
                result @ (ShipOutcome::Shipped | ShipOutcome::AlreadyShipped) => {
                    tracing::info!(job_id, ?result, "SPOD reported a shipment");
                }
                result => tracing::error!(job_id, ?result, "SPOD reported a shipment this shop could not store"),
            }
            Ok(())
        }
    }
}

/// The job an event is about: the partner's order id first, then this shop's own reference,
/// checked against the order, the channel, and the stored partner id. The fallback only applies
/// while the job holds no other partner id, so an orphaned partner order with the same reference
/// can never cancel or ship the active job.
async fn job_of(event: &Event) -> laravel::Result<Option<i64>> {
    if let Some(reference) = &event.external_reference
        && let Some(order) = ProductionSpodOrder::query()
            .filter(ProductionSpodOrder::external_reference.eq(reference.as_str()))
            .first()
            .await?
    {
        return Ok(Some(order.production_job_id));
    }
    let Some((order_id, job_id)) = event.shop_reference.as_deref().and_then(parse_reference) else {
        return Ok(None);
    };
    let Some(job) = ProductionJob::find(job_id).await? else {
        return Ok(None);
    };
    if job.order_id != order_id || job.fulfillment_channel != ProductionChannel::Spod {
        return Ok(None);
    }
    let held = ProductionSpodOrder::query()
        .filter(ProductionSpodOrder::production_job_id.eq(job_id))
        .first()
        .await?
        .and_then(|order| order.external_reference);
    if held.is_some() && held != event.external_reference {
        tracing::warn!(
            job_id,
            "Ignored SPOD webhook shop-reference fallback because the job holds another partner id"
        );
        return Ok(None);
    }

    Ok(Some(job_id))
}

/// The order and job an `ORD-{orderId}-JOB-{jobId}` reference claims; only a claim.
pub fn parse_reference(value: &str) -> Option<(i64, i64)> {
    let (order, job) = value.trim().strip_prefix("ORD-")?.split_once("-JOB-")?;
    let number = |digits: &str| {
        (!digits.is_empty() && digits.len() <= 15 && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| digits.parse().ok())
            .flatten()
    };

    Some((number(order)?, number(job)?))
}

/// This deployment's webhook URL, secret included, or `None` without a usable secret.
pub fn url() -> Option<String> {
    let config = laravel::config();
    let config = config.section::<Spod>();
    let secret = config.webhook_secret()?;
    let path = format!("{PATH}{secret}");

    Some(match &config.webhook_base_url {
        Some(base) if !base.trim().is_empty() => format!("{}{path}", base.trim().trim_end_matches('/')),
        _ => laravel::url::to(&path),
    })
}

/// How one event type is subscribed. `WrongUrl`: subscribed, but to another URL, such as one with
/// an old secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SubscriptionState {
    Active,
    Missing,
    WrongUrl,
}

#[derive(Clone, Debug, Serialize)]
pub struct SubscriptionStatus {
    pub event_type: &'static str,
    pub state: SubscriptionState,
    /// The hosts of this event's subscriptions that miss this deployment; never their paths.
    pub other_hosts: Vec<String>,
}

/// Why the status could not be answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubscriptionProblem {
    /// No secret configured, so there is no URL to compare against.
    NotConfigured,
    /// This deployment's URL is not https (local development): nothing to subscribe.
    NotPublic,
    Partner(SpodError),
}

pub async fn subscriptions(api: &SpodApi) -> Result<Vec<SubscriptionStatus>, SubscriptionProblem> {
    let url = url().ok_or(SubscriptionProblem::NotConfigured)?;
    let listed = api.subscriptions().await.map_err(SubscriptionProblem::Partner)?;

    Ok(status_of(&listed, &url))
}

/// Subscribes every missing event and removes this shop's stale subscriptions (an old secret or
/// host); a receiver outside this shop's webhook path stays. Every step is idempotent, so a run
/// that failed half-way is simply repeated.
pub async fn register(api: &SpodApi) -> Result<Vec<SubscriptionStatus>, SubscriptionProblem> {
    let url = url().ok_or(SubscriptionProblem::NotConfigured)?;
    if !url.starts_with("https://") {
        return Err(SubscriptionProblem::NotPublic);
    }
    let listed = api.subscriptions().await.map_err(SubscriptionProblem::Partner)?;
    for event_type in EVENTS {
        let subscribed: Vec<&Subscription> = listed.iter().filter(|item| item.event_type == event_type).collect();
        for stale in subscribed
            .iter()
            .filter(|item| item.url.as_deref() != Some(url.as_str()) && is_shop_webhook(item.url.as_deref()))
        {
            api.unsubscribe(&stale.id).await.map_err(SubscriptionProblem::Partner)?;
        }
        if !subscribed.iter().any(|item| item.url.as_deref() == Some(url.as_str())) {
            api.subscribe(event_type, &url)
                .await
                .map_err(SubscriptionProblem::Partner)?;
        }
    }

    subscriptions(api).await
}

fn status_of(listed: &[Subscription], url: &str) -> Vec<SubscriptionStatus> {
    EVENTS
        .into_iter()
        .map(|event_type| {
            let subscribed: Vec<&Subscription> = listed.iter().filter(|item| item.event_type == event_type).collect();
            let others: Vec<&&Subscription> = subscribed
                .iter()
                .filter(|item| item.url.as_deref() != Some(url))
                .collect();
            let state = if subscribed.len() > others.len() {
                SubscriptionState::Active
            } else if others.is_empty() {
                SubscriptionState::Missing
            } else {
                SubscriptionState::WrongUrl
            };
            let mut other_hosts: Vec<String> = others.iter().map(|item| host_of(item.url.as_deref())).collect();
            other_hosts.sort();
            other_hosts.dedup();

            SubscriptionStatus {
                event_type,
                state,
                other_hosts,
            }
        })
        .collect()
}

fn parsed(url: Option<&str>) -> Option<laravel::http::client::reqwest::Url> {
    laravel::http::client::reqwest::Url::parse(url?).ok()
}

fn host_of(url: Option<&str>) -> String {
    parsed(url)
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "(no valid URL)".to_owned())
}

fn is_shop_webhook(url: Option<&str>) -> bool {
    parsed(url).is_some_and(|url| url.path().starts_with(PATH))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(body: &str) -> Value {
        serde_json::from_str(body).unwrap()
    }

    #[test]
    fn shipments_are_read_as_bounded_values() {
        let event = parse(&json(
            r#"{"eventType":"Shipment.sent","data":{"shipment":{"orderId":4711,
                "externalOrderReference":"ORD-1-JOB-2","shipping":{"type":{"company":"Deutsche Post"}},
                "tracking":[{"code":" 0034 ","url":"https://evil.example"}]}}}"#,
        ))
        .unwrap();
        assert_eq!(event.external_reference.as_deref(), Some("4711"));
        assert_eq!(
            event.kind,
            EventKind::Shipment {
                carrier: ShippingCarrier::DeutschePost,
                reported_carrier_name: Some("Deutsche Post".into()),
                tracking_number: Some("0034".into()),
            }
        );
    }

    #[test]
    fn unknown_or_anonymous_events_are_ignored() {
        assert_eq!(parse(&json("[]")), None);
        assert_eq!(parse(&json(r#"{"eventType":"Order.processed","data":{}}"#)), None);
        assert_eq!(
            parse(&json(r#"{"eventType":"Order.cancelled","data":{"order":{}}}"#)),
            None
        );
        let cancelled = parse(&json(r#"{"eventType":"Order.cancelled","data":{"order":{"id":"9"}}}"#)).unwrap();
        assert_eq!(cancelled.kind, EventKind::RemoteState(RemoteState::Cancelled));
    }

    #[test]
    fn shop_references_are_only_ours() {
        assert_eq!(parse_reference(" ORD-12-JOB-34 "), Some((12, 34)));
        assert_eq!(parse_reference("ORD-12-JOB-"), None);
        assert_eq!(parse_reference("ORD-1x-JOB-3"), None);
    }

    #[test]
    fn subscriptions_are_compared_with_this_deployment() {
        let url = "https://shop.example/api/production/webhooks/spod/s";
        let subscription = |id: &str, event: &str, url: &str| Subscription {
            id: id.into(),
            event_type: event.into(),
            url: Some(url.into()),
        };
        let status = status_of(
            &[
                subscription("1", "Shipment.sent", url),
                subscription(
                    "2",
                    "Order.cancelled",
                    "https://old.example/api/production/webhooks/spod/x",
                ),
            ],
            url,
        );
        assert_eq!(status[0].state, SubscriptionState::Active);
        assert_eq!(status[1].state, SubscriptionState::WrongUrl);
        assert_eq!(status[1].other_hosts, vec!["old.example".to_owned()]);
        assert_eq!(status[2].state, SubscriptionState::Missing);
    }
}
