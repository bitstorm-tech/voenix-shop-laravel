use laravel::mail::Mailable;
use laravel::time::Dates;
use serde::Serialize;

use crate::models::{OperationsFinding, Order, OrderAddress, OrderItem, PackingLine, SubjectType};

#[derive(Mailable)]
#[mail(subject = "Bitte bestätige deine E-Mail-Adresse")]
pub struct AccountConfirmation {
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "Setze dein Passwort zurück")]
pub struct PasswordReset {
    pub url: String,
}

/// Its link opens the reset form as well, but nobody asked for this mail, so the copy invites.
#[derive(Mailable)]
#[mail(subject = "Dein Zugang zum Voenix Lieferantenportal")]
pub struct SupplierInvitation {
    pub url: String,
}

/// Goes to the new address, which only becomes the account's address once the link is opened.
#[derive(Mailable)]
#[mail(subject = "Bitte bestätige deine neue E-Mail-Adresse")]
pub struct EmailChangeConfirmation {
    pub new_email: String,
    pub url: String,
}

/// Warns the old address that it is about to be replaced.
#[derive(Mailable)]
#[mail(subject = "Änderung deiner E-Mail-Adresse angefordert")]
pub struct EmailChangeNotice {
    pub new_email: String,
}

#[derive(Mailable)]
#[mail(subject = "Dein Passwort wurde geändert")]
pub struct PasswordChanged;

/// Goes to the operations mailbox, not to a customer.
#[derive(Mailable)]
#[mail(subject = "Neue Magic-Coins-Anfrage")]
pub struct MagicCoinRequestAlert {
    pub request_id: i64,
    pub user_email: String,
    pub url: String,
}

/// Never names the number of coins, because the storefront never shows a balance.
#[derive(Mailable)]
#[mail(subject = "Du hast neue Magic Coins erhalten")]
pub struct MagicCoinsGranted {
    pub url: String,
}

/// Sent when an order is placed, before anything is known about the payment, so every sentence
/// is payment-neutral; the link shows the order's real status. Amounts arrive formatted.
#[derive(Mailable)]
#[mail(subject = "Bestellbestätigung #{order_id}")]
pub struct OrderConfirmation {
    pub order_id: i64,
    pub order_date: String,
    pub first_name: String,
    pub items: Vec<OrderConfirmationLine>,
    pub subtotal: String,
    pub shipping_cost: String,
    pub discount: Option<String>,
    pub total: String,
    pub shipping_address: OrderAddress,
    pub billing_address: OrderAddress,
    /// The permanent link to this one order, a bearer credential.
    pub url: String,
}

#[derive(Serialize)]
pub struct OrderConfirmationLine {
    pub article_name: String,
    pub variant_name: String,
    pub quantity: i32,
    pub total_price: String,
}

impl OrderConfirmation {
    pub fn new(order: &Order, items: &[OrderItem]) -> laravel::Result<Self> {
        Ok(Self {
            order_id: order.id,
            order_date: german_date(order)?,
            first_name: order.shipping_address.first_name.clone(),
            items: items
                .iter()
                .map(|item| OrderConfirmationLine {
                    article_name: item.article_name.clone(),
                    variant_name: item.variant_name.clone(),
                    quantity: item.quantity,
                    total_price: euros((item.price_cents + item.prompt_price_cents) * i64::from(item.quantity)),
                })
                .collect(),
            subtotal: euros(order.subtotal_cents),
            shipping_cost: match order.shipping_cost_cents {
                0 => "Kostenlos".to_owned(),
                cents => euros(cents),
            },
            discount: (order.discount_cents > 0).then(|| format!("-{}", euros(order.discount_cents))),
            total: euros(order.total_cents),
            shipping_address: order.shipping_address.clone(),
            billing_address: order.billing_address.clone(),
            url: laravel::url::to(&format!("/order/{}", order.access_token)),
        })
    }
}

/// Tells a producer that an order's PDF landed on their SFTP server.
#[derive(Mailable)]
#[mail(subject = "Neue Bestellung #{order_id} – {file_name}")]
pub struct ProducerPdfNotification {
    pub greeting: String,
    pub order_id: i64,
    pub file_name: String,
    pub destination_label: String,
    pub order_date: String,
    pub item_count: i64,
}

impl ProducerPdfNotification {
    pub fn new(
        order: &Order,
        file_name: &str,
        destination_label: &str,
        producer_name: Option<&str>,
        item_count: i64,
    ) -> laravel::Result<Self> {
        Ok(Self {
            greeting: producer_name.map_or_else(
                || "Sehr geehrte Damen und Herren,".to_owned(),
                |name| format!("Hallo {name},"),
            ),
            order_id: order.id,
            file_name: file_name.to_owned(),
            destination_label: destination_label.to_owned(),
            order_date: german_date(order)?,
            item_count,
        })
    }
}

/// One package of an order left a supplier. It never says the order is complete, since another
/// package may follow, and carries no price. The tracking link is the shop's own.
#[derive(Mailable)]
#[mail(subject = "Dein Paket ist unterwegs – Bestellung ORD-{order_id}")]
pub struct ShippingNotification {
    pub order_id: i64,
    pub first_name: String,
    pub items: Vec<PackingLine>,
    pub carrier_name: Option<String>,
    pub tracking_number: Option<String>,
    pub tracking_url: Option<String>,
    /// The permanent link to this one order, a bearer credential.
    pub url: String,
}

/// Why an operator has to look at a print-on-demand job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpodAlertReason {
    Cancelled,
    NeedsAction,
    OutcomeUnknown,
    SubmissionBlocked,
}

/// The work item the shop sends its operations mailbox about one print-on-demand job. Its copy
/// follows from the bounded reason alone; no partner text ever reaches it.
#[derive(Mailable)]
#[mail(subject = "Aktion nötig: Produktionsauftrag #{job_id} (Bestellung ORD-{order_id})")]
pub struct SpodOpsAlert {
    pub job_id: i64,
    pub order_id: i64,
    pub headline: String,
    pub instruction: String,
    pub external_reference: String,
}

impl SpodOpsAlert {
    pub fn new(job_id: i64, order_id: i64, reason: SpodAlertReason, external_reference: Option<&str>) -> Self {
        let (headline, instruction) = match reason {
            SpodAlertReason::Cancelled => (
                "SPOD hat den Auftrag storniert. Der Auftrag wird nicht produziert.",
                "Bitte im SPOD-Backoffice prüfen und die Bestellung im Shop erstatten oder neu anlegen.",
            ),
            SpodAlertReason::NeedsAction => (
                "SPOD meldet, dass der Auftrag eine Rückmeldung braucht.",
                "Bitte im SPOD-Backoffice nachsehen, was dort offen ist.",
            ),
            SpodAlertReason::OutcomeUnknown => (
                "Zweimal in Folge blieb offen, ob bei SPOD ein Auftrag angelegt wurde. Der Auftrag wurde deshalb angehalten.",
                "Bitte im SPOD-Backoffice nachsehen, ob ein Auftrag mit dieser Bestellnummer existiert, bevor der Auftrag wieder freigegeben wird.",
            ),
            SpodAlertReason::SubmissionBlocked => (
                "Der Auftrag kann bei SPOD nicht angelegt werden und kommt von allein nicht weiter.",
                "Bitte den Fehlercode des Auftrags in der Logistik prüfen: entweder die Stammdaten korrigieren oder die Bestellung erstatten.",
            ),
        };

        Self {
            job_id,
            order_id,
            headline: headline.to_owned(),
            instruction: instruction.to_owned(),
            external_reference: external_reference.unwrap_or("noch keine").to_owned(),
        }
    }
}

/// One mail per scan to the operations mailbox, listing every finding no alert named yet, each with
/// its order's timeline link. It carries no customer data and no provider text.
#[derive(Mailable)]
#[mail(subject = "Betrieb: {counted}")]
pub struct OperationsAlert {
    pub counted: String,
    pub findings: Vec<OperationsAlertLine>,
}

#[derive(Serialize)]
pub struct OperationsAlertLine {
    pub name: &'static str,
    pub subject_type: SubjectType,
    pub subject_id: i64,
    pub order: String,
    pub since: String,
    pub attempts: String,
    pub error_code: String,
    pub timeline_url: Option<String>,
}

impl OperationsAlert {
    pub fn new(findings: &[OperationsFinding]) -> laravel::Result<Self> {
        Ok(Self {
            counted: match findings.len() {
                1 => "1 neuer Befund".to_owned(),
                count => format!("{count} neue Befunde"),
            },
            findings: findings
                .iter()
                .map(|finding| {
                    Ok(OperationsAlertLine {
                        name: finding.kind.german_name(),
                        subject_type: finding.subject_type,
                        subject_id: finding.subject_id,
                        order: finding
                            .order_id
                            .map_or_else(|| "keine".to_owned(), |id| format!("ORD-{id}")),
                        since: finding
                            .since
                            .in_tz("Europe/Berlin")?
                            .format("%d.%m.%Y, %H:%M")
                            .to_string(),
                        attempts: finding
                            .attempt_count
                            .map_or_else(|| "–".to_owned(), |count| count.to_string()),
                        error_code: finding.last_error_code.clone().unwrap_or_else(|| "keine".to_owned()),
                        timeline_url: finding
                            .order_id
                            .map(|id| laravel::url::to(&format!("/admin/orders/{id}"))),
                    })
                })
                .collect::<laravel::Result<_>>()?,
        })
    }
}

fn german_date(order: &Order) -> laravel::Result<String> {
    Ok(order.created_at.in_tz("Europe/Berlin")?.format("%d.%m.%Y").to_string())
}

/// Non-negative cents as German money: `123450` is `1.234,50 €`.
fn euros(cents: i64) -> String {
    let digits = (cents / 100).to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }

    format!("{grouped},{:02} €", cents % 100)
}

#[cfg(test)]
mod tests {
    use super::euros;

    #[test]
    fn amounts_read_as_german_money() {
        assert_eq!(euros(123_450), "1.234,50 €");
        assert_eq!(euros(5), "0,05 €");
        assert_eq!(euros(100_000_000), "1.000.000,00 €");
    }
}
