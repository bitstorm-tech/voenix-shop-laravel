use laravel::auth::policy;
use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Supplier, User};

/// How a supplier's production jobs reach it: a PDF upload over SFTP, or the SPOD print-on-demand API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProductionChannel {
    Sftp,
    Spod,
}

/// The SPOD installation a destination talks to. Its base URL lives in code, never in admin input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SpodEnvironment {
    Production,
    Staging,
}

/// Where a supplier's production jobs go. The SFTP columns are set only on SFTP destinations and
/// `environment` only on SPOD ones; `secret` is the SFTP password or the SPOD access token. Channel
/// and supplier are fixed once created, and a supplier has at most one enabled SPOD destination.
#[model]
pub struct ProductionDestination {
    pub id: i64,
    pub supplier_id: i64,
    pub channel: ProductionChannel,
    pub label: String,
    pub enabled: bool,
    pub notification_email: Option<String>,
    pub notification_name: Option<String>,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub username: Option<String>,
    pub host_key_fingerprint: Option<String>,
    pub remote_path: Option<String>,
    pub environment: Option<SpodEnvironment>,
    #[serde(skip)]
    pub secret: Encrypted<String>,
    pub timeout_seconds: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub supplier: BelongsTo<Supplier>,
}

pub struct ProductionDestinationPolicy;

#[policy]
impl ProductionDestinationPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(ProductionDestination)]
pub struct ProductionDestinationFactory;

impl ProductionDestinationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductionDestination> {
        create!(ProductionDestination {
            supplier: Supplier::factory(),
            channel: ProductionChannel::Sftp,
            label: fake.company(),
            enabled: true,
            host: "sftp.example.test",
            port: 22,
            username: "voenix",
            host_key_fingerprint: "SHA256:fingerprint",
            remote_path: "/",
            secret: "secret",
            timeout_seconds: 30,
        })
    }

    pub fn spod(self) -> Self {
        self.state(|destination, _| {
            destination
                .channel(ProductionChannel::Spod)
                .host(None::<String>)
                .port(None::<i32>)
                .username(None::<String>)
                .host_key_fingerprint(None::<String>)
                .remote_path(None::<String>)
                .environment(SpodEnvironment::Staging)
        })
    }
}
