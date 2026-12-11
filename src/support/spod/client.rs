use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;
use std::time::Duration;

use laravel::http::client::{Attachment, Client, PendingRequest, Response, reqwest};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::stream::TryStreamExt;
use laravel::time::ExactDuration;
use serde::de::{DeserializeOwned, Deserializer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::services::Spod as SpodConfig;
use crate::models::{ProductionDestination, SpodEnvironment, sha256_hex};
use crate::support::logging::error_details;

/// The partner's own maximum page size.
pub const PAGE_LIMIT: usize = 100;

const ACCESS_TOKEN_HEADER: &str = "X-SPOD-ACCESS-TOKEN";
/// The `User-Agent` the partner's image CDN lets through; it answers any other client `403`.
const CDN_USER_AGENT: &str = "Spreadconnect_API_flow";
/// How much of a catalog image is ever held: the same 10 MiB a visitor may upload.
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

/// No redirect is followed, so the access token reaches the partner and nobody else.
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new().configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
});

/// The bounded vocabulary of provider-call failures; the codes travel into the sync report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SpodError {
    /// The rate limit answered `429`.
    RateLimited,
    /// Unreachable, timed out, or answered `5xx`: nothing usable came back.
    ProviderUnavailable,
    /// An answer arrived but could not be read as what this shop expects.
    ProviderAnswerUnreadable,
    /// The partner refused the call with a `4xx` (or a redirect, which is never followed).
    Refused,
}

impl SpodError {
    /// Whether the call may have taken effect anyway: nothing usable came back.
    pub fn is_ambiguous(self) -> bool {
        matches!(self, Self::ProviderUnavailable | Self::ProviderAnswerUnreadable)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::RateLimited => "RATE_LIMITED",
            Self::ProviderUnavailable => "PROVIDER_UNAVAILABLE",
            Self::ProviderAnswerUnreadable => "PROVIDER_ANSWER_UNREADABLE",
            Self::Refused => "REFUSED",
        }
    }
}

impl fmt::Display for SpodError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

pub type SpodResult<T> = Result<T, SpodError>;

/// Where a call goes and how it authenticates: one destination's installation, token and timeout.
/// Never log it; only the destination id may be logged.
#[derive(Clone)]
pub struct SpodApi {
    pub destination_id: i64,
    pub environment: SpodEnvironment,
    token: String,
    pub timeout_seconds: i64,
}

impl SpodApi {
    pub fn of(destination: &ProductionDestination, environment: SpodEnvironment) -> Self {
        Self {
            destination_id: destination.id,
            environment,
            token: destination.secret.to_string(),
            timeout_seconds: destination.timeout_seconds.into(),
        }
    }

    /// One page of the merchant's backoffice articles; paging is the caller's.
    pub async fn articles(&self, limit: usize, offset: usize) -> SpodResult<CatalogPage> {
        let request = CLIENT
            .get(self.url("/articles"))
            .query([("limit", limit), ("offset", offset)]);
        self.call("listing articles", request).await
    }

    /// One page of the stock of every SKU of the merchant's articles; paging is the caller's.
    pub async fn stock(&self, limit: usize, offset: usize) -> SpodResult<StockPage> {
        let request = CLIENT
            .get(self.url("/stock"))
            .query([("limit", limit), ("offset", offset)]);
        self.call("listing stock", request).await
    }

    /// The stock of one SKU; an unknown SKU is refused.
    pub async fn stock_of(&self, sku: &str) -> SpodResult<i32> {
        let request = CLIENT.get(self.url("/stock/{sku}")).url_parameters([("sku", sku)]);
        self.call("reading stock", request).await
    }

    pub async fn size_chart(&self, product_type_id: i64) -> SpodResult<SizeChart> {
        let request = CLIENT.get(self.url(&format!("/productTypes/{product_type_id}/size-chart")));
        self.call("reading a size chart", request).await
    }

    /// Print areas (physical dimensions per view) and the required print DPI.
    pub async fn product_type(&self, product_type_id: i64) -> SpodResult<ProductType> {
        let request = CLIENT.get(self.url(&format!("/productTypes/{product_type_id}")));
        self.call("reading a product type", request).await
    }

    /// Each side of a product type: its placement names and its mockup per colour.
    pub async fn views(&self, product_type_id: i64) -> SpodResult<Views> {
        let request = CLIENT.get(self.url(&format!("/productTypes/{product_type_id}/views")));
        self.call("reading views", request).await
    }

    /// Renders one design on one hotspot of one colour; answers a picture URL per view.
    pub async fn previews(&self, product_type_id: i64, request: &PreviewRequest) -> SpodResult<Previews> {
        let request = CLIENT
            .post(self.url(&format!("/productTypes/{product_type_id}/previews")))
            .json(request);
        self.call("rendering previews", request).await
    }

    /// Uploads one PNG design and answers its id.
    pub async fn upload_design(&self, file_name: &str, png: Vec<u8>) -> SpodResult<String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Uploaded {
            #[serde(deserialize_with = "lenient_id")]
            design_id: String,
        }
        let request = CLIENT
            .post(self.url("/designs/upload"))
            .attach("file", Attachment::from_data(png, file_name).mime("image/png"));
        let uploaded: Uploaded = self.call("uploading a design", request).await?;

        Ok(uploaded.design_id)
    }

    /// The placement names this product type offers for this design.
    pub async fn available_hotspots(&self, product_type_id: i64, design_id: &str) -> SpodResult<Vec<String>> {
        #[derive(Deserialize)]
        struct Hotspots {
            #[serde(default)]
            hotspots: Vec<Named>,
        }
        let request = CLIENT
            .get(self.url(&format!("/productTypes/{product_type_id}/hotspots/design/{{design}}")))
            .url_parameters([("design", design_id)]);
        let answer: Hotspots = self.call("reading available hotspots", request).await?;

        Ok(answer.hotspots.into_iter().map(|hotspot| hotspot.name).collect())
    }

    /// Creates the order in state `NEW`, never `CONFIRMED`: that is what makes an ambiguous creation
    /// repeatable. Answers the partner's order id.
    pub async fn create_order(&self, order: &OrderRequest) -> SpodResult<String> {
        #[derive(Deserialize)]
        struct Created {
            #[serde(deserialize_with = "lenient_id")]
            id: String,
        }
        let mut body = serde_json::to_value(order).map_err(|_| SpodError::Refused)?;
        body["orderItems"] = Value::Array(Vec::new());
        body["state"] = Value::from("NEW");
        body["shipping"]["preferredType"] = Value::from("STANDARD");
        let created: Created = self
            .call("creating an order", CLIENT.post(self.url("/orders")).json(&body))
            .await?;

        Ok(created.id)
    }

    /// `NEW` while inert, `CONFIRMED` once confirmed.
    pub async fn order_state(&self, order_id: &str) -> SpodResult<String> {
        #[derive(Deserialize)]
        struct Order {
            state: String,
        }
        let request = CLIENT
            .get(self.url("/orders/{order}"))
            .url_parameters([("order", order_id)]);
        let order: Order = self.call("reading an order", request).await?;

        Ok(order.state)
    }

    /// Turns the inert `NEW` order into a real one: the moment production is ordered.
    pub async fn confirm_order(&self, order_id: &str) -> SpodResult<()> {
        let request = CLIENT
            .post(self.url("/orders/{order}/confirm"))
            .url_parameters([("order", order_id)]);
        self.send("confirming an order", request).await.map(drop)
    }

    /// The account's webhook subscriptions. A subscription's URL carries this shop's secret, so it
    /// is compared and never logged or answered.
    pub async fn subscriptions(&self) -> SpodResult<Vec<Subscription>> {
        self.call("listing subscriptions", CLIENT.get(self.url("/subscriptions")))
            .await
    }

    pub async fn subscribe(&self, event_type: &str, url: &str) -> SpodResult<()> {
        let request = CLIENT
            .post(self.url("/subscriptions"))
            .json(serde_json::json!({ "eventType": event_type, "url": url }));
        self.send("creating a subscription", request).await.map(drop)
    }

    pub async fn unsubscribe(&self, subscription_id: &str) -> SpodResult<()> {
        let request = CLIENT
            .delete(self.url("/subscriptions/{subscription}"))
            .url_parameters([("subscription", subscription_id)]);
        self.send("deleting a subscription", request).await.map(drop)
    }

    /// Makes the partner send one webhook event for an order without changing it. The endpoints
    /// exist on staging only; the caller checks the environment.
    pub async fn simulate(&self, order_id: &str, event: SimulatedEvent) -> SpodResult<()> {
        let request = CLIENT
            .post(self.url("/orders/{order}/simulate/{event}"))
            .url_parameters([("order", order_id), ("event", event.path_segment())]);
        self.send("simulating an event", request).await.map(drop)
    }

    fn url(&self, path: &str) -> String {
        let base = match self.environment {
            SpodEnvironment::Production => "https://rest.spod.com",
            SpodEnvironment::Staging => "https://rest.spod-staging.com",
        };

        format!("{base}{path}")
    }

    async fn call<T: DeserializeOwned>(&self, what: &str, request: PendingRequest) -> SpodResult<T> {
        let response = self.send(what, request).await?;

        response.json().map_err(|_| {
            tracing::error!(
                destination = self.destination_id,
                "SPOD {what} produced an answer that could not be read"
            );
            SpodError::ProviderAnswerUnreadable
        })
    }

    /// One paced call. A refusal's body is never read, and nothing the partner wrote is logged.
    async fn send(&self, what: &str, request: PendingRequest) -> SpodResult<Response> {
        if let Err(error) = pace(&self.token).await {
            tracing::error!(
                destination = self.destination_id,
                error = error_details(&error),
                "SPOD call could not be paced"
            );
            return Err(SpodError::RateLimited);
        }
        let response = request
            .header(ACCESS_TOKEN_HEADER, &self.token)
            .timeout(self.timeout_seconds.seconds())
            .send()
            .await
            .map_err(|error| unavailable(self.destination_id, what, &error))?;
        if !response.successful() {
            tracing::warn!(
                destination = self.destination_id,
                status = response.status().as_u16(),
                "SPOD {what} was refused"
            );
            return Err(refusal_of(&response));
        }

        Ok(response)
    }
}

/// SKU → quantity, and the size of the whole listing. Strict on purpose: a SKU missing from a complete
/// listing counts as sold out, so a page that cannot be read must not count.
#[derive(Debug, Deserialize)]
pub struct StockPage {
    pub items: HashMap<String, i32>,
    pub count: usize,
}

/// The one order shape this shop sends; the client adds the partner's fixed fields.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderRequest {
    pub external_order_reference: String,
    pub email: String,
    pub phone: String,
    pub shipping: OrderShipping,
    pub one_time_items: Vec<OneTimeItem>,
}

#[derive(Debug, Serialize)]
pub struct OrderShipping {
    pub address: OrderAddress,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderAddress {
    pub first_name: String,
    pub last_name: String,
    pub street: String,
    pub city: String,
    pub country: String,
    pub zip_code: String,
}

/// One printable product: one per product type, design, placement and price, with a quantity line
/// per size and colour. The partner refuses an order without the customer's price per piece.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OneTimeItem {
    pub product_type_id: i64,
    pub quantity_items: Vec<QuantityItem>,
    pub configurations: Vec<Configuration>,
    pub customer_price_per_item: Price,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuantityItem {
    pub quantity: i32,
    pub size_id: i64,
    pub appearance_id: i64,
}

#[derive(Debug, Serialize)]
pub struct Configuration {
    pub image: ConfigurationImage,
    pub view: String,
    pub hotspot: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigurationImage {
    pub design_id: String,
}

/// An amount in euros as a decimal number: `14.99`, not cents.
#[derive(Debug, Serialize)]
pub struct Price {
    pub amount: f64,
    pub currency: &'static str,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    #[serde(deserialize_with = "lenient_id")]
    pub id: String,
    pub event_type: String,
    #[serde(default)]
    pub url: Option<String>,
}

/// The staging simulations of the events this shop acts on; `Order.needs-action` has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SimulatedEvent {
    ShipmentSent,
    OrderCancelled,
}

impl SimulatedEvent {
    fn path_segment(self) -> &'static str {
        match self {
            Self::ShipmentSent => "shipment-sent",
            Self::OrderCancelled => "order-cancelled",
        }
    }
}

/// One downloaded image and the content type it was served with.
pub struct Download {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

/// Fetches an image by a URL a previous answer carried: https only, no token, no redirect, only an
/// `image/*` answer of at most 10 MiB, and not paced. Only the host is ever logged.
pub async fn download(url: &str, timeout_seconds: i64) -> SpodResult<Download> {
    let Some(host) = reqwest::Url::parse(url)
        .ok()
        .filter(|parsed| parsed.scheme() == "https")
        .and_then(|parsed| parsed.host_str().filter(|host| !host.is_empty()).map(str::to_owned))
    else {
        tracing::warn!("SPOD image download refused: the answered URL is not an https URL");
        return Err(SpodError::ProviderAnswerUnreadable);
    };
    let response = CLIENT
        .get(url)
        .user_agent(CDN_USER_AGENT)
        .timeout(timeout_seconds.seconds())
        .stream()
        .await
        .map_err(|error| unavailable(0, &format!("image download from {host}"), &error))?;
    if !response.successful() {
        tracing::warn!(
            host,
            status = response.status().as_u16(),
            "SPOD image download was refused"
        );
        let status = response.status().as_u16();
        return Err(refusal_of_status(status));
    }
    let content_type = response
        .header("content-type")
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !content_type.starts_with("image/") {
        tracing::warn!(host, "SPOD image download did not answer an image");
        return Err(SpodError::ProviderAnswerUnreadable);
    }
    let mut chunks = response.chunks();
    let mut bytes = Vec::new();
    loop {
        match chunks.try_next().await {
            Ok(Some(chunk)) => {
                if bytes.len() + chunk.len() > MAX_IMAGE_BYTES {
                    tracing::warn!(host, "SPOD image download is larger than {MAX_IMAGE_BYTES} bytes");
                    return Err(SpodError::ProviderAnswerUnreadable);
                }
                bytes.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(error) => return Err(unavailable(0, &format!("image download from {host}"), &error)),
        }
    }

    Ok(Download { bytes, content_type })
}

/// Waits for this call's slot. The partner allows 60 calls per minute and account, and web, worker
/// and scheduler all call it, so the slots are booked per token in the shared cache.
async fn pace(token: &str) -> laravel::Result<()> {
    let interval = laravel::config().section::<SpodConfig>().request_interval_ms;
    if interval == 0 {
        return Ok(());
    }
    let limit = Limit::per(1, ExactDuration::from(Duration::from_millis(interval)));
    let key = format!("spod-api:{}", sha256_hex(token.as_bytes()));
    while let Err(throttled) = rate_limit::attempt(&key, limit).await? {
        laravel::task::sleep(throttled.retry_after()).await;
    }

    Ok(())
}

fn unavailable(destination: i64, what: &str, error: &laravel::http::client::Error) -> SpodError {
    let reason = if error.is_timeout() {
        "did not answer in time"
    } else {
        "failed"
    };
    tracing::error!(destination, "SPOD {what} {reason}");
    SpodError::ProviderUnavailable
}

fn refusal_of(response: &Response) -> SpodError {
    refusal_of_status(response.status().as_u16())
}

fn refusal_of_status(status: u16) -> SpodError {
    match status {
        429 => SpodError::RateLimited,
        500.. => SpodError::ProviderUnavailable,
        _ => SpodError::Refused,
    }
}

/// One page of the merchant's articles. `count` is the size of the whole catalog and the one field
/// without a usable default: a page without it says nothing about completeness.
#[derive(Debug, Default, Deserialize)]
pub struct CatalogPage {
    #[serde(default)]
    pub items: Vec<CatalogArticle>,
    #[serde(default)]
    pub count: Option<usize>,
}

/// Every field except an id has a default, so a missing field becomes an empty value the sync can
/// judge instead of an unreadable page.
#[derive(Clone, Debug, Deserialize)]
pub struct CatalogArticle {
    #[serde(deserialize_with = "lenient_id")]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub variants: Vec<CatalogVariant>,
    #[serde(default)]
    pub images: Vec<CatalogImage>,
}

/// One colour × size. `product_type_id`, `appearance_id` and `size_id` are the triple an order is
/// placed with and a variant is matched by, never `id`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogVariant {
    #[serde(deserialize_with = "lenient_id")]
    pub id: String,
    #[serde(default, deserialize_with = "product_id")]
    pub product_type_id: i64,
    #[serde(default)]
    pub product_type_name: String,
    #[serde(default, deserialize_with = "product_id")]
    pub appearance_id: i64,
    #[serde(default)]
    pub appearance_name: String,
    #[serde(default)]
    pub appearance_color_value: Option<String>,
    #[serde(default, deserialize_with = "product_id")]
    pub size_id: i64,
    #[serde(default)]
    pub size_name: String,
    #[serde(default)]
    pub sku: Option<String>,
    /// What the merchant pays the partner, in net euros; garbled reads as none.
    #[serde(default, deserialize_with = "lossy")]
    pub b2b_price: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogImage {
    #[serde(deserialize_with = "lenient_id")]
    pub id: String,
    #[serde(default, deserialize_with = "product_id")]
    pub product_id: i64,
    #[serde(default, deserialize_with = "optional_product_id")]
    pub appearance_id: Option<i64>,
    #[serde(default)]
    pub image_url: String,
}

impl CatalogImage {
    /// The partner writes the literal placeholder `lookupId` where the product id belongs, and the
    /// CDN answers that with a `404`; the id is in the same answer.
    pub fn download_url(&self) -> String {
        if self.product_id > 0 {
            self.image_url
                .replace("/products/lookupId/", &format!("/products/{}/", self.product_id))
        } else {
            self.image_url.clone()
        }
    }
}

/// The size chart of a product type: its picture, and per size the value of each letter of the
/// picture in millimetres. A garbled field costs only itself.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeChart {
    #[serde(default)]
    pub size_image_url: Option<String>,
    #[serde(default, deserialize_with = "lossy")]
    pub sizes: Vec<SizeChartSize>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeChartSize {
    #[serde(default, deserialize_with = "lossy_product_id")]
    pub size_id: i64,
    #[serde(default, deserialize_with = "lossy")]
    pub name: String,
    #[serde(default, deserialize_with = "lossy")]
    pub measurements: Vec<SizeChartMeasurement>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeChartMeasurement {
    #[serde(default, deserialize_with = "lossy")]
    pub name: String,
    #[serde(default, deserialize_with = "lossy")]
    pub value_mm: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductType {
    #[serde(default)]
    pub print_type: Vec<PrintType>,
    #[serde(default)]
    pub print_areas: Vec<PrintArea>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PrintType {
    #[serde(default)]
    pub dpi: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintArea {
    #[serde(default)]
    pub view: String,
    #[serde(default)]
    pub width_mm: Option<f64>,
    #[serde(default)]
    pub height_mm: Option<f64>,
    #[serde(default)]
    pub width_inch: Option<f64>,
    #[serde(default)]
    pub height_inch: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Views {
    #[serde(default)]
    pub views: Vec<View>,
}

/// One side of a product type (`FRONT`, `BACK`), its placements, and its mockup per colour.
#[derive(Clone, Debug, Deserialize)]
pub struct View {
    #[serde(deserialize_with = "lenient_id")]
    pub id: String,
    #[serde(default)]
    pub hotspots: Vec<Named>,
    #[serde(default)]
    pub images: Vec<ViewImage>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewImage {
    #[serde(deserialize_with = "lenient_id")]
    pub appearance_id: String,
    pub image: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Named {
    pub name: String,
}

/// One preview to render. The partner accepts only multiples of 50 for `width` and `height`, and
/// writes the colour id as a string here.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRequest {
    pub configurations: Vec<PreviewConfiguration>,
    pub appearance_id: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewConfiguration {
    pub design_id: String,
    pub hotspot: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct Previews {
    #[serde(default)]
    pub images: Vec<PreviewImage>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewImage {
    pub url: String,
    #[serde(default, deserialize_with = "lenient_id")]
    pub view_id: String,
}

/// The partner's colour value as a lowercase `#rrggbb`, or `None` when it is not one. A two-tone
/// garment lists its colours separated by commas and only the first is taken.
pub fn parse_color_hex(value: Option<&str>) -> Option<String> {
    let first = value?.split(',').next().unwrap_or_default().trim();
    let digits = first.strip_prefix('#').unwrap_or(first);
    if !matches!(digits.len(), 3 | 6) || !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let six: String = if digits.len() == 3 {
        digits.chars().flat_map(|digit| [digit, digit]).collect()
    } else {
        digits.to_owned()
    };

    Some(format!("#{}", six.to_ascii_lowercase()))
}

/// An id the partner writes as a number or as a string, read as a string either way.
fn lenient_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::String(id) => Ok(id),
        Value::Number(id) => Ok(id.to_string()),
        _ => Err(serde::de::Error::custom("an id must be a string or a number")),
    }
}

/// A product id the partner writes as a number or as a quoted number.
fn product_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    product_id_of(&Value::deserialize(deserializer)?).ok_or_else(|| serde::de::Error::custom("not a product id"))
}

fn optional_product_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i64>, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::Null => Ok(None),
        value => product_id_of(&value)
            .map(Some)
            .ok_or_else(|| serde::de::Error::custom("not a product id")),
    }
}

fn lossy_product_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    Ok(product_id_of(&Value::deserialize(deserializer)?).unwrap_or(0))
}

fn product_id_of(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => {
            let digits = text.strip_prefix('-').unwrap_or(text);
            (!digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit()))
                .then(|| text.parse().ok())
                .flatten()
        }
        _ => None,
    }
}

/// A field that reads as its empty value when it is garbled.
fn lossy<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(deserializer: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(deserializer)?).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_values_read_as_lowercase_six_digit_hex() {
        assert_eq!(parse_color_hex(Some("#FFAA00")), Some("#ffaa00".into()));
        assert_eq!(parse_color_hex(Some("fa0")), Some("#ffaa00".into()));
        assert_eq!(parse_color_hex(Some(" #123456 , #abcdef")), Some("#123456".into()));
        assert_eq!(parse_color_hex(Some("red")), None);
        assert_eq!(parse_color_hex(Some("#12345")), None);
        assert_eq!(parse_color_hex(None), None);
    }

    #[test]
    fn catalog_answers_are_read_leniently() {
        let page: CatalogPage = serde_json::from_value(serde_json::json!({
            "count": 1,
            "items": [{
                "id": 17,
                "variants": [{ "id": "v1", "productTypeId": "812", "appearanceId": 2, "sizeId": 3, "b2bPrice": "x" }],
                "images": [{ "id": 5, "productId": 9, "appearanceId": null,
                    "imageUrl": "https://image.spreadshirtmedia.net/image-server/v1/products/lookupId/views/1" }],
            }],
        }))
        .unwrap();
        let article = &page.items[0];
        assert_eq!(article.id, "17");
        assert_eq!(article.variants[0].product_type_id, 812);
        assert_eq!(article.variants[0].b2b_price, None);
        assert_eq!(
            article.images[0].download_url(),
            "https://image.spreadshirtmedia.net/image-server/v1/products/9/views/1"
        );

        let chart: SizeChart = serde_json::from_value(serde_json::json!({ "sizes": "garbled" })).unwrap();
        assert!(chart.sizes.is_empty());
    }
}
