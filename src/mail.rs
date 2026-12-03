use laravel::mail::Mailable;
use laravel::time::Dates;
use serde::Serialize;

use crate::models::{Order, OrderAddress, OrderItem};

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
            order_date: order.created_at.in_tz("Europe/Berlin")?.format("%d.%m.%Y").to_string(),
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
