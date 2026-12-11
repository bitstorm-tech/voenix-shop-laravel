use laravel::auth::policy;
use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{
    Order, ProductionChannel, ProductionDelivery, ProductionJobItem, ProductionRequest, ProductionSpodOrder, Supplier,
    User,
};

/// The carriers a shipment may name. The shipping mail leaves under the shop's name, so its
/// tracking link is built here from the carrier and never taken from whoever reported it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ShippingCarrier {
    Dhl,
    Dpd,
    Gls,
    Hermes,
    Ups,
    DeutschePost,
    Other,
}

/// One supplier's share of a paid order. Its channel is frozen at the split; `prepared_at` is the
/// channel-neutral "ready to ship": the PDF exists (SFTP) or the partner confirmed the order
/// (SPOD). A shipment has exactly one reporter, a user or a channel.
#[model]
pub struct ProductionJob {
    pub id: i64,
    pub order_id: i64,
    pub supplier_id: i64,
    pub fulfillment_channel: ProductionChannel,
    pub file_name: String,
    pub content_sha256: Option<String>,
    #[default]
    pub generation_attempt_count: i32,
    pub last_generation_error_code: Option<String>,
    pub created_at: Timestamp,
    pub generated_at: Option<Timestamp>,
    pub prepared_at: Option<Timestamp>,
    pub shipped_at: Option<Timestamp>,
    pub shipped_by_user_id: Option<i64>,
    pub shipped_by_channel: Option<ProductionChannel>,
    pub shipping_carrier: Option<ShippingCarrier>,
    pub shipping_carrier_reported: Option<String>,
    pub tracking_number: Option<String>,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub supplier: BelongsTo<Supplier>,
    #[has_many]
    pub production_job_items: HasMany<ProductionJobItem>,
    #[has_many]
    pub production_deliveries: HasMany<ProductionDelivery>,
    #[has_one]
    pub production_spod_order: HasOne<Option<ProductionSpodOrder>>,
}

/// Why a job's PDF cannot be handed out: not yet, not any more, or not the generated one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactProblem {
    NotGenerated,
    Missing,
    DigestMismatch,
}

impl ArtifactProblem {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotGenerated => "ARTIFACT_NOT_GENERATED",
            Self::Missing => "ARTIFACT_MISSING",
            Self::DigestMismatch => "ARTIFACT_DIGEST_MISMATCH",
        }
    }
}

impl ProductionJob {
    /// The jobs whose order's production was not stopped by a cancellation: the only ones a stage
    /// picks up or starts.
    pub fn is_active() -> Condition {
        let stopped = ProductionRequest::query()
            .filter(ProductionRequest::cancelled_at.is_not_null())
            .select_column(ProductionRequest::order_id);

        Self::order_id.is_not_in(stopped)
    }

    /// The PDF artifacts can outgrow the default read limit; nothing else on this path is held whole.
    const MAX_ARTIFACT_BYTES: u64 = 256 * 1024 * 1024;

    /// `ORD-{orderId}`: the order label every PDF page and every job screen shows.
    pub fn order_label(order_id: i64) -> String {
        format!("ORD-{order_id}")
    }

    /// `ORD-{orderId}.pdf`: the producer-facing name of the download, the artifact and the upload.
    pub fn pdf_file_name(order_id: i64) -> String {
        format!("{}.pdf", Self::order_label(order_id))
    }

    /// `ORD-{orderId}-JOB-{jobId}`: the reference this shop and the partner's backoffice both show.
    pub fn spod_reference(&self) -> String {
        format!("{}-JOB-{}", Self::order_label(self.order_id), self.id)
    }

    /// The job id keeps two suppliers' copies of `ORD-{orderId}.pdf` apart.
    pub fn artifact_path(&self) -> String {
        format!("production-artifacts/{}/{}", self.id, self.file_name)
    }

    /// The stored PDF, verified against the digest recorded at generation: tampered or lost bytes
    /// never reach a supplier.
    pub async fn artifact(&self) -> laravel::Result<Result<Vec<u8>, ArtifactProblem>> {
        let Some(expected) = &self.content_sha256 else {
            return Ok(Err(ArtifactProblem::NotGenerated));
        };
        let bytes = match storage::get_with_limit(&self.artifact_path(), Self::MAX_ARTIFACT_BYTES).await {
            Ok(bytes) => bytes.to_vec(),
            Err(error) if error.is::<storage::NotFound>() => return Ok(Err(ArtifactProblem::Missing)),
            Err(error) => return Err(error),
        };
        if sha256_hex(&bytes) != expected.to_ascii_lowercase() {
            return Ok(Err(ArtifactProblem::DigestMismatch));
        }

        Ok(Ok(bytes))
    }
}

/// The lowercase hex SHA-256 the artifact is recorded by.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

impl ShippingCarrier {
    /// How the carrier is named to a customer; `None` where the shop has no name to print.
    pub fn display_name(self) -> Option<&'static str> {
        match self {
            Self::Dhl => Some("DHL"),
            Self::Dpd => Some("DPD"),
            Self::Gls => Some("GLS"),
            Self::Hermes => Some("Hermes"),
            Self::Ups => Some("UPS"),
            Self::DeutschePost => Some("Deutsche Post"),
            Self::Other => None,
        }
    }

    /// The carrier's tracking page for the number, or `None` without a page or a number.
    pub fn tracking_url(self, tracking_number: Option<&str>) -> Option<String> {
        let template = match self {
            Self::Dhl => "https://www.dhl.de/de/privatkunden/pakete-empfangen/verfolgen.html?piececode=",
            Self::Dpd => "https://tracking.dpd.de/status/de_DE/parcel/",
            Self::Gls => "https://gls-group.com/DE/de/paketverfolgung?match=",
            Self::Hermes => "https://www.myhermes.de/empfangen/sendungsverfolgung/sendungsinformation/#",
            Self::Ups => "https://www.ups.com/track?loc=de_DE&tracknum=",
            Self::DeutschePost => "https://www.deutschepost.de/de/s/sendungsverfolgung.html?piececode=",
            Self::Other => return None,
        };
        let number = tracking_number.filter(|number| !number.trim().is_empty())?;

        Some(format!("{template}{}", percent_encoded(number)))
    }

    /// The carrier a channel reported, matched case- and separator-insensitively ("Deutsche
    /// Post", "deutsche_post"), and `Other` for anything else: never a guess.
    pub fn of_reported_name(name: &str) -> Self {
        let normalized = name
            .trim()
            .to_uppercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("_");

        match normalized.as_str() {
            "DHL" => Self::Dhl,
            "DPD" => Self::Dpd,
            "GLS" => Self::Gls,
            "HERMES" => Self::Hermes,
            "UPS" => Self::Ups,
            "DEUTSCHE_POST" => Self::DeutschePost,
            _ => Self::Other,
        }
    }
}

/// Percent-encodes everything but the unreserved characters, a space as `%20`: two templates end
/// in a path segment and a fragment, where `+` would be a literal plus.
fn percent_encoded(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

pub struct ProductionJobPolicy;

#[policy]
impl ProductionJobPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin
    }

    /// A supplier login works its own supplier's jobs; which ones is a query scope, not a check.
    pub fn fulfill(user: &User) -> bool {
        user.supplier_id.is_some()
    }
}

#[factory(ProductionJob)]
pub struct ProductionJobFactory;

impl ProductionJobFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<ProductionJob> {
        create!(ProductionJob {
            order: Order::factory(),
            supplier: Supplier::factory(),
            fulfillment_channel: ProductionChannel::Sftp,
            file_name: "ORD-1.pdf",
        })
    }

    /// A job whose PDF exists, so it may be shipped.
    pub fn prepared(self) -> Self {
        self.state(|job, _| {
            job.content_sha256(sha256_hex(b""))
                .generated_at(laravel::now())
                .prepared_at(laravel::now())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ShippingCarrier;

    #[test]
    fn reported_carrier_names_map_onto_the_bounded_list() {
        assert_eq!(
            ShippingCarrier::of_reported_name(" Deutsche Post "),
            ShippingCarrier::DeutschePost
        );
        assert_eq!(
            ShippingCarrier::of_reported_name("deutsche_post"),
            ShippingCarrier::DeutschePost
        );
        assert_eq!(ShippingCarrier::of_reported_name("dhl"), ShippingCarrier::Dhl);
        assert_eq!(ShippingCarrier::of_reported_name("Pigeon"), ShippingCarrier::Other);
        assert_eq!(ShippingCarrier::of_reported_name("OTHER"), ShippingCarrier::Other);
    }

    #[test]
    fn tracking_links_encode_the_number_and_need_one() {
        assert_eq!(
            ShippingCarrier::Dpd.tracking_url(Some("12 3+4")).as_deref(),
            Some("https://tracking.dpd.de/status/de_DE/parcel/12%203%2B4")
        );
        assert_eq!(ShippingCarrier::Dhl.tracking_url(Some(" ")), None);
        assert_eq!(ShippingCarrier::Other.tracking_url(Some("1")), None);
    }
}
