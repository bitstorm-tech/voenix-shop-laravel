//! The production PDF of one supplier's share of an order, in the layout the producers' machines
//! expect: an address page of 239 × 99 mm, then one page per physical unit with the order label
//! in the left column, the print image in the middle, and the article text in the right column.

use std::collections::HashMap;
use std::sync::LazyLock;

use krilla::Document;
use krilla::geom::{Point, Size, Transform};
use krilla::image::Image;
use krilla::page::PageSettings;
use krilla::paint::Stroke;
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};
use laravel::storage;
use skrifa::instance::{LocationRef, Size as FontSize};
use skrifa::{FontRef, MetadataProvider};

use super::{ProductionItem, ProductionOrder};
use crate::models::ProductionJob;

/// Why a PDF cannot be rendered; each is retryable and doubles as the job's generation code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfError {
    /// A line's print image does not exist.
    MissingImage,
    /// The image exists but cannot be decoded.
    UnreadableImage,
    /// No line for the supplier, a non-positive quantity or measurement, a page too narrow.
    InvalidSource,
    /// The renderer failed unexpectedly.
    RenderFailure,
}

impl PdfError {
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingImage => "MISSING_IMAGE",
            Self::UnreadableImage => "UNREADABLE_IMAGE",
            Self::InvalidSource => "INVALID_SOURCE",
            Self::RenderFailure => "RENDER_FAILURE",
        }
    }
}

const PAGE_WIDTH_MM: f32 = 239.0;
const PAGE_HEIGHT_MM: f32 = 99.0;
const MM_PER_PT: f32 = 25.4 / 72.0;
const SIDE_COLUMN_WIDTH_PT: f32 = 20.0;
const SIDE_COLUMN_WIDTH_MM: f32 = SIDE_COLUMN_WIDTH_PT * MM_PER_PT;
const ORDER_LABEL_FONT_SIZE: f32 = 9.0;
const NAME_FONT_SIZE: f32 = 12.0;
const ADDRESS_FONT_SIZE: f32 = 11.0;
const ITEM_INFO_FONT_SIZE: f32 = 8.0;
const LINE_HEIGHT_FACTOR: f32 = 1.2;
/// The font has no bold face; a fill plus a stroke this thick approximates one.
const BOLD_STROKE_FACTOR: f32 = 0.03;
const MAX_IMAGE_BYTES: u64 = 64 * 1024 * 1024;

/// Liberation Sans, the font the previous renderers used: extended Latin plus Cyrillic, so every
/// name a customer typed prints.
static FONT_BYTES: &[u8] = include_bytes!("../../../resources/fonts/LiberationSans-Regular.ttf");
static FONT: LazyLock<Font> =
    LazyLock::new(|| Font::new(FONT_BYTES.to_vec().into(), 0).expect("the bundled font is a valid TrueType font"));

fn mm(value: f32) -> f32 {
    value / MM_PER_PT
}

/// Renders one supplier's share of the order. A missing or unreadable image is a typed failure,
/// never a blank page.
pub async fn render(order: &ProductionOrder, supplier_id: i64) -> laravel::Result<Result<Vec<u8>, PdfError>> {
    let items = order.share(supplier_id);
    if items.is_empty() {
        return Ok(Err(PdfError::InvalidSource));
    }
    if let Some(error) = first_item_error(&items).await? {
        return Ok(Err(error));
    }
    let Some(images) = decode_images(&items).await? else {
        return Ok(Err(PdfError::UnreadableImage));
    };

    Ok(document(order, &items, &images).map_err(|error| {
        tracing::error!(order_id = order.order.id, ?error, "Production PDF rendering failed");
        PdfError::RenderFailure
    }))
}

async fn first_item_error(items: &[&ProductionItem]) -> laravel::Result<Option<PdfError>> {
    for item in items {
        let line = &item.line;
        let measurements = [
            line.print_template_width_mm,
            line.print_template_height_mm,
            line.document_format_width_mm,
            line.document_format_height_mm,
        ];
        let page_width_mm = line
            .document_format_width_mm
            .map_or(PAGE_WIDTH_MM, |width| width as f32);
        if line.quantity < 1
            || measurements.iter().flatten().any(|&value| value <= 0)
            || line.document_format_margin_bottom_mm.is_some_and(|margin| margin < 0)
            || page_width_mm <= 2.0 * SIDE_COLUMN_WIDTH_MM
        {
            return Ok(Some(PdfError::InvalidSource));
        }
        if storage::missing(&item.image_path).await? {
            return Ok(Some(PdfError::MissingImage));
        }
    }

    Ok(None)
}

/// Every distinct print image decoded, or `None` when one cannot be. Every source format takes the
/// same path: decoded to RGBA and embedded as pixels.
async fn decode_images(items: &[&ProductionItem]) -> laravel::Result<Option<HashMap<String, Image>>> {
    let mut images = HashMap::new();
    for item in items {
        if images.contains_key(&item.image_path) {
            continue;
        }
        let bytes = storage::get_with_limit(&item.image_path, MAX_IMAGE_BYTES).await?;
        let Ok(decoded) = image::load_from_memory(&bytes) else {
            tracing::warn!("A production image cannot be decoded");
            return Ok(None);
        };
        let rgba = decoded.to_rgba8();
        let (width, height) = rgba.dimensions();
        images.insert(
            item.image_path.clone(),
            Image::from_rgba8(rgba.into_raw(), width, height),
        );
    }

    Ok(Some(images))
}

fn document(
    order: &ProductionOrder,
    items: &[&ProductionItem],
    images: &HashMap<String, Image>,
) -> Result<Vec<u8>, String> {
    let label = ProductionJob::order_label(order.order.id);
    let address = &order.order.shipping_address;
    let mut document = Document::new();

    page(
        &mut document,
        PAGE_WIDTH_MM,
        PAGE_HEIGHT_MM,
        |surface, width, height| {
            left_column(surface, height, &label, ORDER_LABEL_FONT_SIZE);
            centered_block(
                surface,
                width,
                height,
                &[
                    (
                        format!("{} {}", address.first_name, address.last_name),
                        NAME_FONT_SIZE,
                        true,
                    ),
                    (
                        format!("{} {}", address.street, address.house_number),
                        ADDRESS_FONT_SIZE,
                        false,
                    ),
                    (
                        format!("{} {}", address.postal_code, address.city),
                        ADDRESS_FONT_SIZE,
                        false,
                    ),
                    (address.country.clone(), ADDRESS_FONT_SIZE, false),
                ],
            );
        },
    )?;

    let units: Vec<&ProductionItem> = items
        .iter()
        .flat_map(|item| std::iter::repeat_n(*item, item.line.quantity as usize))
        .collect();
    for (index, item) in units.iter().enumerate() {
        let line = &item.line;
        let width_mm = line
            .document_format_width_mm
            .map_or(PAGE_WIDTH_MM, |width| width as f32);
        let height_mm = line
            .document_format_height_mm
            .map_or(PAGE_HEIGHT_MM, |height| height as f32);
        let image = images.get(&item.image_path).ok_or("a validated line lost its image")?;
        let info = [
            Some(line.article_name.as_str()),
            line.supplier_article_number
                .as_deref()
                .filter(|number| !number.is_empty()),
            Some(line.variant_name.as_str()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" | ");

        page(&mut document, width_mm, height_mm, |surface, width, height| {
            left_column(
                surface,
                height,
                &format!("{label} ({}/{})", index + 1, units.len()),
                ORDER_LABEL_FONT_SIZE,
            );
            item_image(surface, image.clone(), item, width_mm, height_mm);
            right_column(surface, width, height, &info, ITEM_INFO_FONT_SIZE);
        })?;
    }

    document.finish().map_err(|error| format!("{error:?}"))
}

fn page(
    document: &mut Document,
    width_mm: f32,
    height_mm: f32,
    draw: impl FnOnce(&mut Surface<'_>, f32, f32),
) -> Result<(), String> {
    let (width, height) = (mm(width_mm), mm(height_mm));
    let settings = PageSettings::from_wh(width, height).ok_or("a page has no area")?;
    let mut page = document.start_page_with(settings);
    let mut surface = page.surface();
    draw(&mut surface, width, height);
    surface.finish();
    page.finish();

    Ok(())
}

/// Reads bottom-to-top, centered in the left side column.
fn left_column(surface: &mut Surface<'_>, height: f32, text: &str, size: f32) {
    let metrics = metrics();
    let baseline = SIDE_COLUMN_WIDTH_PT / 2.0 + (metrics.ascent - metrics.descent) * size / 2.0;
    let start = (height + metrics.width(text, size)) / 2.0;
    surface.push_transform(&Transform::from_row(0.0, -1.0, 1.0, 0.0, baseline, start));
    draw_text(surface, text, size);
    surface.pop();
}

/// Reads top-to-bottom, centered in the right side column.
fn right_column(surface: &mut Surface<'_>, width: f32, height: f32, text: &str, size: f32) {
    let metrics = metrics();
    let baseline = width - SIDE_COLUMN_WIDTH_PT / 2.0 - (metrics.ascent - metrics.descent) * size / 2.0;
    let start = (height - metrics.width(text, size)) / 2.0;
    surface.push_transform(&Transform::from_row(0.0, 1.0, -1.0, 0.0, baseline, start));
    draw_text(surface, text, size);
    surface.pop();
}

/// One block centered between the left column and the right page edge.
fn centered_block(surface: &mut Surface<'_>, width: f32, height: f32, lines: &[(String, f32, bool)]) {
    let metrics = metrics();
    let center = SIDE_COLUMN_WIDTH_PT + (width - SIDE_COLUMN_WIDTH_PT) / 2.0;
    let total: f32 = lines.iter().map(|(_, size, _)| size * LINE_HEIGHT_FACTOR).sum();
    let mut line_top = (height - total) / 2.0;
    for (text, size, bold) in lines {
        let line_height = size * LINE_HEIGHT_FACTOR;
        let gap = (line_height - (metrics.ascent + metrics.descent) * size) / 2.0;
        let baseline = line_top + gap + metrics.ascent * size;
        if *bold {
            surface.set_stroke(Some(Stroke {
                width: size * BOLD_STROKE_FACTOR,
                ..Stroke::default()
            }));
        }
        surface.push_transform(&Transform::from_translate(
            center - metrics.width(text, *size) / 2.0,
            baseline,
        ));
        draw_text(surface, text, *size);
        surface.pop();
        surface.set_stroke(None);
        line_top += line_height;
    }
}

pub(crate) fn draw_text(surface: &mut Surface<'_>, text: &str, size: f32) {
    surface.draw_text(
        Point::from_xy(0.0, 0.0),
        FONT.clone(),
        size,
        text,
        false,
        TextDirection::LeftToRight,
    );
}

/// With a print template the image is confined to the template width, sits on the bottom margin,
/// and is centered; without one it is centered between the side columns. It always scales to fit,
/// keeping its aspect ratio.
fn item_image(surface: &mut Surface<'_>, image: Image, item: &ProductionItem, width_mm: f32, height_mm: f32) {
    let line = &item.line;
    let align_bottom = line.print_template_width_mm.is_some() && line.print_template_height_mm.is_some();
    let (mut box_left, mut box_right, mut box_bottom) =
        (SIDE_COLUMN_WIDTH_PT, mm(width_mm) - SIDE_COLUMN_WIDTH_PT, 0.0);
    if let (true, Some(template_width)) = (align_bottom, line.print_template_width_mm) {
        let available = width_mm - 2.0 * SIDE_COLUMN_WIDTH_MM;
        let padding = ((available - template_width as f32) / 2.0).max(0.0);
        box_left = mm(SIDE_COLUMN_WIDTH_MM + padding);
        box_right = mm(width_mm - SIDE_COLUMN_WIDTH_MM - padding);
        box_bottom = mm(line.document_format_margin_bottom_mm.unwrap_or(0) as f32);
    }
    let box_width = box_right - box_left;
    let box_height = mm(height_mm) - box_bottom;
    let (pixels_wide, pixels_high) = image.size();
    let scale = (box_width / pixels_wide as f32).min(box_height / pixels_high as f32);
    let (drawn_width, drawn_height) = (pixels_wide as f32 * scale, pixels_high as f32 * scale);
    let bottom = if align_bottom {
        box_bottom
    } else {
        box_bottom + (box_height - drawn_height) / 2.0
    };
    let Some(size) = Size::from_wh(drawn_width, drawn_height) else {
        return;
    };

    surface.push_transform(&Transform::from_translate(
        box_left + (box_width - drawn_width) / 2.0,
        mm(height_mm) - bottom - drawn_height,
    ));
    surface.draw_image(image, size);
    surface.pop();
}

/// The font's vertical metrics per point of size, the descent positive, and its advance widths.
pub(crate) struct Metrics {
    ascent: f32,
    descent: f32,
}

impl Metrics {
    pub(crate) fn width(&self, text: &str, size: f32) -> f32 {
        let font = FontRef::new(FONT_BYTES).expect("the bundled font is a valid TrueType font");
        let charmap = font.charmap();
        let advances = font.glyph_metrics(FontSize::unscaled(), LocationRef::default());
        let units_per_em = f32::from(font.metrics(FontSize::unscaled(), LocationRef::default()).units_per_em);
        let units: f32 = text
            .chars()
            .map(|character| {
                advances
                    .advance_width(charmap.map(character).unwrap_or_default())
                    .unwrap_or(0.0)
            })
            .sum();

        units / units_per_em * size
    }
}

pub(crate) fn metrics() -> Metrics {
    let font = FontRef::new(FONT_BYTES).expect("the bundled font is a valid TrueType font");
    let metrics = font.metrics(FontSize::unscaled(), LocationRef::default());
    let units_per_em = f32::from(metrics.units_per_em);

    Metrics {
        ascent: metrics.ascent / units_per_em,
        descent: -metrics.descent / units_per_em,
    }
}
