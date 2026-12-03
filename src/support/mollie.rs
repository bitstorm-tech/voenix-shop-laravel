//! Mollie, the payment provider: create a payment, read it, cancel it. Every way a call can fail
//! ends in `None` with the reason in the log. Nothing Mollie wrote and no customer data is logged.

use std::sync::LazyLock;

use laravel::http::client::{Client, Response, reqwest};
use laravel::prelude::*;
use laravel::str;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::services::Mollie;
use crate::models::{Order, OrderAddress, PaymentStatus};

const PAYMENTS_URL: &str = "https://api.mollie.com/v2/payments";
const TIMEOUT_SECONDS: i64 = 8;
/// The `integer` columns of an order hold at most this many cents.
const MAX_CENTS: i64 = 2_147_483_647;

static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new().configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()))
});

/// A payment as Mollie reports it, in the fields the shop reads. Amounts are cumulative cents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MolliePayment {
    pub id: String,
    pub status: PaymentStatus,
    pub amount_cents: i64,
    pub refunded_cents: i64,
    pub charged_back_cents: i64,
    pub checkout_url: Option<String>,
}

#[derive(Deserialize)]
struct Answer {
    id: String,
    status: String,
    amount: Amount,
    #[serde(rename = "amountRefunded")]
    amount_refunded: Option<Amount>,
    #[serde(rename = "amountChargedBack")]
    amount_charged_back: Option<Amount>,
    #[serde(rename = "_links")]
    links: Option<Links>,
}

#[derive(Deserialize)]
struct Amount {
    currency: String,
    value: String,
}

#[derive(Deserialize)]
struct Links {
    checkout: Option<Link>,
}

#[derive(Deserialize)]
struct Link {
    href: String,
}

/// Starts the payment of the order's total. The fresh idempotency key makes a retried request
/// answer the same payment instead of a second one.
pub async fn create(order: &Order) -> Option<MolliePayment> {
    let redirect_url = format!("{}?orderId={}", laravel::url::to("/order-confirmation"), order.id);
    let body = json!({
        "amount": { "currency": "EUR", "value": amount_text(order.total_cents) },
        "description": format!("Order #{}", order.id),
        "redirectUrl": redirect_url,
        "webhookUrl": webhook_url(),
        "billingAddress": address(order, &order.billing_address),
        "shippingAddress": address(order, &order.shipping_address),
        "metadata": { "orderId": order.id },
    });
    let what = format!("creating the payment of order {}", order.id);
    let response = request(reqwest::Method::POST, PAYMENTS_URL)
        .header("idempotency-key", str::uuid().to_string())
        .json(body)
        .await;
    let created = read(response, &what)?;
    if created.checkout_url.as_deref().is_none_or(|url| url.trim().is_empty()) {
        tracing::error!("Mollie answered {what} without a checkout URL");
        return None;
    }

    Some(created)
}

pub async fn find(mollie_payment_id: &str) -> Option<MolliePayment> {
    // The id may come from a webhook, so it must not be able to change the URL's path...
    if !is_payment_id(mollie_payment_id) {
        tracing::error!("A Mollie payment id was malformed");
        return None;
    }
    let what = format!("reading payment {mollie_payment_id}");
    let response = request(reqwest::Method::GET, &payment_url(mollie_payment_id)).await;
    let found = read(response, &what)?;
    if found.id != mollie_payment_id {
        tracing::error!("Mollie answered {what} with a different payment");
        return None;
    }

    Some(found)
}

/// Best effort: whether Mollie cancelled the payment.
pub async fn cancel(mollie_payment_id: &str) -> bool {
    match request(reqwest::Method::DELETE, &payment_url(mollie_payment_id)).await {
        Ok(response) if response.successful() => true,
        Ok(response) => {
            tracing::warn!(
                status = response.status().as_u16(),
                "Mollie refused to cancel payment {mollie_payment_id}"
            );
            false
        }
        Err(error) => {
            tracing::error!(
                timeout = error.is_timeout(),
                "The Mollie payment could not be cancelled"
            );
            false
        }
    }
}

/// The URL Mollie reports status changes to, carrying the shared secret in its path.
pub fn webhook_url() -> String {
    let secret = laravel::config()
        .section::<Mollie>()
        .webhook_secret
        .clone()
        .unwrap_or_default();

    laravel::url::to(&format!("/api/payments/webhook/{secret}"))
}

fn request(method: reqwest::Method, url: &str) -> laravel::http::client::PendingRequest {
    let api_key = laravel::config()
        .section::<Mollie>()
        .api_key
        .clone()
        .unwrap_or_default();

    CLIENT
        .request(method, url)
        .header("authorization", format!("Bearer {api_key}"))
        .timeout(TIMEOUT_SECONDS.seconds())
}

fn payment_url(mollie_payment_id: &str) -> String {
    format!("{PAYMENTS_URL}/{mollie_payment_id}")
}

fn is_payment_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The payment in a successful answer, or `None` for a refusal or an answer that cannot be used.
fn read(response: Result<Response, laravel::http::client::Error>, what: &str) -> Option<MolliePayment> {
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            tracing::error!(timeout = error.is_timeout(), "Mollie could not be reached while {what}");
            return None;
        }
    };
    if !response.successful() {
        tracing::error!(status = response.status().as_u16(), "Mollie refused {what}");
        return None;
    }
    let Ok(answer) = response.json::<Answer>() else {
        tracing::error!("Mollie's answer could not be read while {what}");
        return None;
    };
    let Some(status) = status_of(&answer.status) else {
        tracing::error!("Mollie reported an unknown payment status while {what}");
        return None;
    };
    let cents = |amount: Option<&Amount>, name: &str| {
        let cents = amount.map_or(Some(0), cents_of);
        if cents.is_none() {
            tracing::error!("Mollie reported an unusable {name} while {what}");
        }
        cents
    };

    Some(MolliePayment {
        id: answer.id,
        status,
        amount_cents: cents(Some(&answer.amount), "amount")?,
        refunded_cents: cents(answer.amount_refunded.as_ref(), "refunded amount")?,
        charged_back_cents: cents(answer.amount_charged_back.as_ref(), "charged-back amount")?,
        checkout_url: answer.links.and_then(|links| links.checkout).map(|link| link.href),
    })
}

fn address(order: &Order, address: &OrderAddress) -> Value {
    let street_and_number = match address.house_number.trim() {
        "" => address.street.clone(),
        number => format!("{} {number}", address.street),
    };
    let mut fields = json!({
        "givenName": address.first_name,
        "familyName": address.last_name,
        "email": order.email,
        "streetAndNumber": street_and_number,
        "city": address.city,
        "postalCode": address.postal_code,
        "country": address.country,
    });
    // Mollie refuses the whole payment over one malformed field, so a phone that is no valid number is left out...
    if let Some(phone) = order.phone.as_deref().and_then(|phone| e164(phone, &address.country)) {
        fields["phone"] = json!(phone);
    }

    fields
}

/// Integer cents as the exact two-decimal string Mollie requires: `4070` is `"40.70"`.
fn amount_text(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// Mollie's amount in cents, or `None` unless it is EUR with at most two significant decimals that
/// fits an order. Nothing is rounded into something plausible: the amount check on `PAID` is the
/// one guard against paying too little.
fn cents_of(amount: &Amount) -> Option<i64> {
    if amount.currency.trim() != "EUR" {
        return None;
    }
    let value = amount.value.trim();
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    let fraction = fraction.trim_end_matches('0');
    let digits = |text: &str| text.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) || fraction.len() > 2 {
        return None;
    }
    let cents = whole.parse::<i64>().ok()?.checked_mul(100)? + format!("{fraction:0<2}").parse::<i64>().ok()?;

    (cents <= MAX_CENTS).then_some(cents)
}

fn status_of(word: &str) -> Option<PaymentStatus> {
    serde_json::from_value(json!(word.trim().to_uppercase())).ok()
}

/// The phone in E.164, read in the address's country unless it carries its own `+` prefix.
fn e164(phone: &str, country: &str) -> Option<String> {
    let phone = phone.trim();
    let region = if phone.starts_with('+') {
        None
    } else {
        Some(country.parse().ok()?)
    };
    let number = phonenumber::parse(region, phone).ok()?;

    phonenumber::is_valid(&number).then(|| number.format().mode(phonenumber::Mode::E164).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eur(value: &str) -> Amount {
        Amount {
            currency: "EUR".to_owned(),
            value: value.to_owned(),
        }
    }

    #[test]
    fn amounts_go_out_with_two_decimals() {
        assert_eq!(amount_text(4070), "40.70");
        assert_eq!(amount_text(5), "0.05");
    }

    #[test]
    fn only_exact_euro_amounts_are_read() {
        assert_eq!(cents_of(&eur("40.70")), Some(4070));
        assert_eq!(cents_of(&eur("40.700")), Some(4070));
        assert_eq!(cents_of(&eur("12")), Some(1200));
        assert_eq!(cents_of(&eur("40.705")), None);
        assert_eq!(cents_of(&eur("-1.00")), None);
        assert_eq!(cents_of(&eur("99999999.00")), None);
        assert_eq!(
            cents_of(&Amount {
                currency: "USD".to_owned(),
                value: "1.00".to_owned()
            }),
            None
        );
    }

    #[test]
    fn statuses_are_read_in_any_case() {
        assert_eq!(status_of("paid"), Some(PaymentStatus::Paid));
        assert_eq!(status_of("canceled"), Some(PaymentStatus::Canceled));
        assert_eq!(status_of("refunded"), None);
    }

    #[test]
    fn phones_become_e164_or_are_left_out() {
        assert_eq!(e164("030 12345678", "DE").as_deref(), Some("+493012345678"));
        assert_eq!(e164("+43 1 5354321", "DE").as_deref(), Some("+4315354321"));
        assert_eq!(e164("12", "DE"), None);
    }
}
