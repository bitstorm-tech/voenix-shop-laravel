//! The invoice of one paid order, rendered on every download and stored nowhere. Everything it
//! prints comes from the order's snapshot and the day it was paid, except the seller, which is code:
//! changing it changes old invoices too. The invoice number is the order number.

use std::collections::BTreeMap;

use krilla::Document;
use krilla::color::luma;
use krilla::geom::{PathBuilder, Transform};
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::surface::Surface;
use laravel::time::Dates;

use crate::mail::euros;
use crate::models::{Order, OrderEvent, OrderItem};
use crate::support::pricing::divide_rounded;
use crate::support::production::pdf::{draw_text, metrics};

/// The seller every invoice names (§ 14 Abs. 4 UStG); the same data the imprint page shows.
const SELLER: Seller = Seller {
    name: "JoTo AI GbR",
    representatives: "Josef Bauer & Thomas Pränger",
    street: "Wallbergstr. 18",
    city: "83607 Holzkirchen",
    country: "Deutschland",
    email: "write-us@voenix.shop",
    vat_id: "DE455554144",
};

struct Seller {
    name: &'static str,
    representatives: &'static str,
    street: &'static str,
    city: &'static str,
    country: &'static str,
    email: &'static str,
    vat_id: &'static str,
}

/// One VAT rate of an invoice: the gross amount charged at it and the net and tax it contains.
#[derive(Debug, PartialEq, Eq)]
pub struct VatRate {
    pub percent: i32,
    pub gross: i64,
    pub net: i64,
    pub tax: i64,
}

/// The tax of an invoice, one entry per rate, highest rate first. Prices are gross. Shipping and
/// the discount follow the goods they belong to, so their difference is split over the rates in
/// proportion to the goods' gross amounts, the last rate taking the rounding remainder; the entries
/// therefore add up to the order's total exactly. One split rather than two, so a free order with
/// two rates never leaves one at -1 cent...
pub fn vat_breakdown(order: &Order, items: &[OrderItem]) -> Vec<VatRate> {
    let mut goods = BTreeMap::<i32, i64>::new();
    for item in items {
        *goods.entry(item.vat_percent).or_default() += line_total(item);
    }
    let goods_total: i64 = goods.values().sum();
    let last = goods.len().saturating_sub(1);
    let adjustment = order.shipping_cost_cents - order.discount_cents;
    let mut adjustment_left = adjustment;

    goods
        .into_iter()
        .rev()
        .enumerate()
        .map(|(index, (percent, goods_gross))| {
            let share = if index == last || goods_total == 0 {
                adjustment_left
            } else {
                divide_rounded(adjustment * goods_gross, goods_total)
            };
            adjustment_left -= share;
            let gross = goods_gross + share;
            let net = divide_rounded(gross * 100, 100 + i64::from(percent));
            VatRate {
                percent,
                gross,
                net,
                tax: gross - net,
            }
        })
        .collect()
}

/// The invoice of a paid order as a PDF: number and date, both parties, the lines, the tax.
pub async fn render(order: &Order) -> laravel::Result<Vec<u8>> {
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::position)
        .get()
        .await?;
    let paid = OrderEvent::query()
        .filter(OrderEvent::order_id.eq(order.id) & OrderEvent::kind.eq("ORDER_PAID"))
        .order_by(OrderEvent::occurred_at.desc())
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("the paid order {} has no ORDER_PAID event", order.id)))?;
    let paid_on = paid.occurred_at.in_tz("Europe/Berlin")?.format("%d.%m.%Y").to_string();

    document(order.id, layout(order, &items, &paid_on))
}

const PAGE_WIDTH: f32 = 595.28;
const PAGE_HEIGHT: f32 = 841.89;
const TOP: f32 = 60.0;
const LEFT: f32 = 57.0;
const RIGHT: f32 = PAGE_WIDTH - 57.0;
/// The lowest baseline the content may reach; the footer lives below it.
const BOTTOM: f32 = PAGE_HEIGHT - 90.0;
/// The left edge of the description and the right edges of the amount columns.
const DESCRIPTION: f32 = LEFT + 28.0;
const QUANTITY: f32 = 345.0;
const UNIT: f32 = 420.0;
const VAT: f32 = 465.0;
const TOTAL: f32 = RIGHT;

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
}

#[derive(Clone, Copy)]
enum Ink {
    Black,
    Grey,
}

enum Mark {
    Text {
        text: String,
        x: f32,
        y: f32,
        size: f32,
        ink: Ink,
    },
    Rule(f32),
}

/// The marks of every page, top-down: `y` is the baseline of the next line.
struct Layout {
    pages: Vec<Vec<Mark>>,
    y: f32,
}

impl Layout {
    fn write(&mut self, text: &str, x: f32, size: f32, align: Align, ink: Ink) {
        let x = match align {
            Align::Left => x,
            Align::Right => x - metrics().width(text, size),
        };
        let mark = Mark::Text {
            text: text.to_owned(),
            x,
            y: self.y,
            size,
            ink,
        };
        self.page().push(mark);
    }

    fn rule(&mut self, y: f32) {
        self.page().push(Mark::Rule(y));
    }

    /// Starts a new page unless `needed` points still fit; answers whether it did.
    fn new_page_if_below(&mut self, needed: f32) -> bool {
        if self.y + needed <= BOTTOM {
            return false;
        }
        self.pages.push(Vec::new());
        self.y = TOP;

        true
    }

    fn page(&mut self) -> &mut Vec<Mark> {
        self.pages.last_mut().expect("a layout always has a page")
    }
}

fn layout(order: &Order, items: &[OrderItem], paid_on: &str) -> Vec<Vec<Mark>> {
    let mut page = Layout {
        pages: vec![Vec::new()],
        y: TOP,
    };
    let text = |page: &mut Layout, text: &str, x: f32| page.write(text, x, 10.0, Align::Left, Ink::Black);
    let amount = |page: &mut Layout, text: &str, x: f32| page.write(text, x, 10.0, Align::Right, Ink::Black);

    page.write(
        &format!("{} · {} · {}", SELLER.name, SELLER.street, SELLER.city),
        LEFT,
        8.0,
        Align::Left,
        Ink::Grey,
    );
    page.y += 20.0;
    let billing = &order.billing_address;
    for line in [
        format!("{} {}", billing.first_name, billing.last_name),
        format!("{} {}", billing.street, billing.house_number),
        format!("{} {}", billing.postal_code, billing.city),
        billing.country.clone(),
    ] {
        page.write(&line, LEFT, 11.0, Align::Left, Ink::Black);
        page.y += 14.0;
    }

    page.y += 40.0;
    page.write("Rechnung", LEFT, 20.0, Align::Left, Ink::Black);
    page.y += 26.0;
    let number = order.id.to_string();
    for (label, value) in [
        ("Rechnungsnummer", number.as_str()),
        ("Bestellnummer", number.as_str()),
        ("Rechnungsdatum", paid_on),
        ("Leistungsdatum", "entspricht dem Rechnungsdatum"),
    ] {
        text(&mut page, label, LEFT);
        text(&mut page, value, LEFT + 110.0);
        page.y += 14.0;
    }

    page.y += 20.0;
    let header = |page: &mut Layout| {
        for (label, x, align) in [
            ("Pos.", LEFT, Align::Left),
            ("Artikel", DESCRIPTION, Align::Left),
            ("Menge", QUANTITY, Align::Right),
            ("Einzelpreis", UNIT, Align::Right),
            ("MwSt.", VAT, Align::Right),
            ("Gesamt", TOTAL, Align::Right),
        ] {
            page.write(label, x, 9.0, align, Ink::Grey);
        }
        page.y += 6.0;
        page.rule(page.y);
        page.y += 14.0;
    };
    header(&mut page);
    for (index, item) in items.iter().enumerate() {
        let description = wrap(
            &format!("{} – {}", item.article_name, item.variant_name),
            10.0,
            QUANTITY - 40.0 - DESCRIPTION,
        );
        if page.new_page_if_below(description.len() as f32 * 13.0) {
            header(&mut page);
        }
        text(&mut page, &(index + 1).to_string(), LEFT);
        amount(&mut page, &item.quantity.to_string(), QUANTITY);
        amount(&mut page, &euros(item.price_cents + item.prompt_price_cents), UNIT);
        amount(&mut page, &format!("{} %", item.vat_percent), VAT);
        amount(&mut page, &euros(line_total(item)), TOTAL);
        for line in &description {
            text(&mut page, line, DESCRIPTION);
            page.y += 13.0;
        }
        page.y += 3.0;
    }

    let breakdown = vat_breakdown(order, items);
    page.new_page_if_below(80.0 + breakdown.len() as f32 * 28.0);
    page.rule(page.y - 8.0);
    page.y += 8.0;
    let sum = |page: &mut Layout, label: &str, value: &str, size: f32| {
        page.write(label, UNIT - 60.0, size, Align::Left, Ink::Black);
        page.write(value, TOTAL, size, Align::Right, Ink::Black);
        page.y += size + 5.0;
    };
    sum(&mut page, "Zwischensumme", &euros(order.subtotal_cents), 10.0);
    sum(&mut page, "Versand", &euros(order.shipping_cost_cents), 10.0);
    if order.discount_cents > 0 {
        sum(&mut page, "Rabatt", &format!("-{}", euros(order.discount_cents)), 10.0);
    }
    page.y += 3.0;
    sum(&mut page, "Gesamtbetrag", &euros(order.total_cents), 12.0);
    page.y += 6.0;
    for rate in &breakdown {
        sum(
            &mut page,
            &format!("Nettobetrag {} %", rate.percent),
            &euros(rate.net),
            9.0,
        );
        sum(&mut page, &format!("MwSt. {} %", rate.percent), &euros(rate.tax), 9.0);
    }

    page.y += 20.0;
    page.new_page_if_below(20.0);
    text(
        &mut page,
        &format!("Der Gesamtbetrag wurde am {paid_on} bezahlt. Vielen Dank für Ihre Bestellung!"),
        LEFT,
    );

    page.pages
}

fn document(order_id: i64, pages: Vec<Vec<Mark>>) -> laravel::Result<Vec<u8>> {
    let mut document = Document::new();
    document.set_metadata(
        Metadata::new()
            .title(format!("Rechnung {order_id}"))
            .authors(vec![SELLER.name.to_owned()]),
    );
    let footer = footer();
    for marks in &pages {
        let settings = PageSettings::from_wh(PAGE_WIDTH, PAGE_HEIGHT).expect("an A4 page has an area");
        let mut page = document.start_page_with(settings);
        let mut surface = page.surface();
        for mark in marks.iter().chain(&footer) {
            draw(&mut surface, mark);
        }
        surface.finish();
        page.finish();
    }

    document
        .finish()
        .map_err(|error| laravel::Error::msg(format!("the invoice of order {order_id} failed to render: {error:?}")))
}

fn footer() -> Vec<Mark> {
    [
        format!("{} · Vertreten durch {}", SELLER.name, SELLER.representatives),
        format!("{} · {} · {}", SELLER.street, SELLER.city, SELLER.country),
        format!("{} · USt-IdNr. {}", SELLER.email, SELLER.vat_id),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, text)| Mark::Text {
        text,
        x: LEFT,
        y: PAGE_HEIGHT - 60.0 + index as f32 * 11.0,
        size: 8.0,
        ink: Ink::Grey,
    })
    .collect()
}

fn draw(surface: &mut Surface<'_>, mark: &Mark) {
    match mark {
        Mark::Text { text, x, y, size, ink } => {
            let color = match ink {
                Ink::Black => luma::Color::black(),
                Ink::Grey => grey(),
            };
            surface.set_fill(Some(Fill {
                paint: color.into(),
                ..Fill::default()
            }));
            surface.push_transform(&Transform::from_translate(*x, *y));
            draw_text(surface, text, *size);
            surface.pop();
        }
        Mark::Rule(y) => {
            let mut path = PathBuilder::new();
            path.move_to(LEFT, *y);
            path.line_to(RIGHT, *y);
            let Some(path) = path.finish() else {
                return;
            };
            surface.set_fill(None);
            surface.set_stroke(Some(Stroke {
                paint: grey().into(),
                width: 0.5,
                ..Stroke::default()
            }));
            surface.draw_path(&path);
            surface.set_stroke(None);
        }
    }
}

fn grey() -> luma::Color {
    luma::Color::new(102)
}

fn line_total(item: &OrderItem) -> i64 {
    (item.price_cents + item.prompt_price_cents) * i64::from(item.quantity)
}

/// `text` broken at spaces into lines no wider than `width`; a single overlong word stays whole.
fn wrap(text: &str, size: f32, width: f32) -> Vec<String> {
    let metrics = metrics();
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if !current.is_empty() && metrics.width(&candidate, size) > width {
            lines.push(std::mem::replace(&mut current, word.to_owned()));
        } else {
            current = candidate;
        }
    }
    lines.push(current);

    lines
}
