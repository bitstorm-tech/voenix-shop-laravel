use std::collections::HashMap;

use laravel::db;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::config::services::Operations;
use crate::http::handlers::admin::spod_webhook_subscriptions;
use crate::models::{
    ProductionChannel, ProductionDestination, ProductionDestinationPolicy, SpodEnvironment, Supplier, User,
};
use crate::support::constraints;
use crate::support::production::webhook::{self, SubscriptionStatus};
use crate::support::spod::client::SpodApi;
use crate::support::spod::sync;

#[laravel::input(fills = ProductionDestination)]
#[validate(authorize(ProductionDestinationPolicy::manage))]
pub struct ProductionDestinationInput {
    #[validate(required, exists(Supplier::id), label = "supplier")]
    pub supplier_id: i64,
    pub channel: ProductionChannel,
    #[validate(required, max_length(255))]
    pub label: String,
    #[serde(default)]
    pub enabled: bool,
    #[validate(max_length(255), email)]
    pub notification_email: Option<String>,
    #[validate(max_length(255))]
    pub notification_name: Option<String>,
    #[validate(required_if(channel, "SFTP"), prohibited_unless(channel, "SFTP"), max_length(255))]
    pub host: Option<String>,
    #[validate(required_if(channel, "SFTP"), prohibited_unless(channel, "SFTP"), between(1, 65535))]
    pub port: Option<i32>,
    #[validate(required_if(channel, "SFTP"), prohibited_unless(channel, "SFTP"), max_length(255))]
    pub username: Option<String>,
    #[validate(
        required_if(channel, "SFTP"),
        prohibited_unless(channel, "SFTP"),
        max_length(255),
        label = "host key fingerprint"
    )]
    pub host_key_fingerprint: Option<String>,
    #[validate(required_if(channel, "SFTP"), prohibited_unless(channel, "SFTP"), max_length(1024))]
    pub remote_path: Option<String>,
    #[validate(required_if(channel, "SPOD"), prohibited_unless(channel, "SPOD"))]
    pub environment: Option<SpodEnvironment>,
    /// Write-only: left out on an update, the stored secret stays.
    #[validate(max_length(512))]
    pub secret: Sometimes<String>,
    #[validate(between(1, 3600), label = "timeout")]
    pub timeout_seconds: i32,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(ProductionDestinationPolicy::manage, ()).await?;

    let destinations = ProductionDestination::query()
        .with(ProductionDestination::supplier)
        .order_by(ProductionDestination::supplier_id)
        .order_by(ProductionDestination::id)
        .get()
        .await?;
    let suppliers = Supplier::query()
        .order_by(Supplier::name)
        .order_by(Supplier::id)
        .get()
        .await?;

    let mut spod_syncs = HashMap::new();
    for destination in destinations
        .iter()
        .filter(|destination| destination.channel == ProductionChannel::Spod)
    {
        spod_syncs.insert(destination.id, sync::state(destination.id).await?);
    }

    let spod_destinations: Vec<ProductionDestination> = destinations
        .iter()
        .filter(|destination| destination.channel == ProductionChannel::Spod)
        .cloned()
        .collect();

    head::merge(Head::new().title("Production Destinations"));

    Ok(inertia::render(
        "Admin/ProductionDestinations/Index",
        props! {
            destinations,
            suppliers,
            spod_syncs,
            spod_webhooks => inertia::defer(async move || webhook_reports(spod_destinations).await),
        },
    ))
}

pub async fn store(Valid(input): Valid<ProductionDestinationInput>) -> laravel::Result<Redirect> {
    refuse_unattended_spod(input.channel)?;
    if input.secret.is_missing() {
        match input.channel {
            ProductionChannel::Sftp => invalid!(secret => "The password is required."),
            ProductionChannel::Spod => invalid!(secret => "The access token is required."),
        }
    }

    let destination = or_spod_taken(create!(ProductionDestination { ..input }).await)?;

    inertia::flash("toast", format!("{} was created.", destination.label))?;

    Ok(redirect!(index))
}

pub async fn update(
    mut destination: ProductionDestination,
    Valid(input): Valid<ProductionDestinationInput>,
) -> laravel::Result<Redirect> {
    if input.channel != destination.channel {
        invalid!(channel => "The channel cannot be changed after creation.");
    }
    if input.supplier_id != destination.supplier_id {
        invalid!(supplier_id => "The supplier cannot be changed after creation.");
    }
    refuse_unattended_spod(input.channel)?;

    or_spod_taken(update!(destination { ..input }).await)?;

    inertia::flash("toast", format!("{} was saved.", destination.label))?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, destination: ProductionDestination) -> laravel::Result<Redirect> {
    user.authorize(ProductionDestinationPolicy::manage, ()).await?;

    let toast = format!("{} was deleted.", destination.label);
    match destination.delete().await {
        Err(error) if constraints::is_foreign_key_violation(&error) => {
            invalid!(destination => "This destination is in use and cannot be deleted. Disable it instead.")
        }
        result => result?,
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(index))
}

/// A SPOD job is shipped by the partner's webhook alone, and a blocked one waits for an operator the
/// alert mail calls; without either, orders would sit unnoticed.
fn refuse_unattended_spod(channel: ProductionChannel) -> laravel::Result<()> {
    if channel != ProductionChannel::Spod {
        return Ok(());
    }
    if webhook::url().is_none() {
        invalid!(channel => "SPOD needs PRODUCTION_SPOD_WEBHOOK_SECRET (at least 32 characters) to be configured.");
    }
    if laravel::config().section::<Operations>().alert_emails().is_empty() {
        invalid!(channel => "SPOD needs OPERATIONS_ALERT_EMAIL to be configured.");
    }

    Ok(())
}

/// The partner's subscriptions of every SPOD destination, by destination id.
async fn webhook_reports(destinations: Vec<ProductionDestination>) -> laravel::Result<HashMap<i64, WebhookReport>> {
    let mut reports = HashMap::new();
    for destination in destinations {
        let Some(environment) = destination.environment else {
            continue;
        };
        let report = match webhook::subscriptions(&SpodApi::of(&destination, environment)).await {
            Ok(subscriptions) => WebhookReport {
                subscriptions,
                problem: None,
            },
            Err(problem) => WebhookReport {
                subscriptions: Vec::new(),
                problem: Some(spod_webhook_subscriptions::problem_message(problem)),
            },
        };
        reports.insert(destination.id, report);
    }

    Ok(reports)
}

#[derive(Serialize)]
struct WebhookReport {
    subscriptions: Vec<SubscriptionStatus>,
    problem: Option<String>,
}

fn or_spod_taken<T>(result: laravel::Result<T>) -> laravel::Result<T> {
    match result {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(channel => "This supplier already has an enabled SPOD destination. Disable it first.")
        }
        result => result,
    }
}
