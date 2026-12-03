//! Where the partner prints on a product type, measured from pairs of complementary previews. The API
//! says nothing about where a hotspot lies on a mockup, nor which part of a design the product shows.
//! A run uploads two complementary designs (`A` and `B = 255 - A`), lets the partner render both on
//! each front hotspot, and subtracts the two previews:
//!
//! - Outside the print area both previews show the same mockup pixels, so `B - A` is zero whatever
//!   the garment's colour or texture.
//! - Inside it the red channel flips from 0 to 255, which yields the visible mask; shading only scales
//!   the signal.
//! - Green and blue carry a self-synchronising binary ruler along X and Y. Its zero crossings recover
//!   the full design frame to sub-pixel precision even when large parts of the design are hidden.

use std::collections::HashMap;
use std::io::Cursor;

use base64::Engine;
use laravel::numeric::Decimal;

use crate::models::PrintFrame;
use crate::support::spod::client::{
    PreviewConfiguration, PreviewRequest, ProductType, SpodApi, SpodError, SpodResult, View, Views, download,
};

/// A 9-stripe alternating ruler of 13 units. Every consecutive pair of stripe widths together with
/// its alternating sign occurs exactly once.
const RULER_WIDTHS: [u32; 9] = [1, 1, 2, 2, 2, 1, 1, 2, 1];
const RULER_TOTAL: u32 = 13;

/// The standard calibration edge; enlarged from `printAreas` and `dpi` for large or high-DPI items.
const CALIBRATION_EDGE_PIXELS: u32 = 4000;
const MAX_LARGE_CALIBRATION_EDGE: u32 = 8000;
const DEFAULT_PRINT_DPI: f64 = 200.0;
/// Headroom above `inch * dpi`, so rounding never drops below the partner's minimum DPI.
const DPI_SAFETY_MARGIN: f64 = 1.05;
/// The partner takes multiples of 50; 1000 px make a pixel a tenth of a percent.
const PREVIEW_EDGE_PIXELS: u32 = 1000;
/// The minimum channel change out of 255 that counts as a printed pixel.
const MIN_SIGNAL: f32 = 12.0;
/// The normalised profile magnitude firmly inside a positive or negative stripe.
const MIN_SOLID_PROFILE: f64 = 0.25;
/// The widest gap across which a sign flip still counts as one zero crossing.
const MAX_CROSSING_GAP: usize = 12;
const MIN_CROSSING_SEPARATION: f64 = 4.0;
const MIN_AXIS_SCORE: f64 = 0.75;
const MIN_CONTAINMENT_PERCENT: u64 = 90;
const MIN_2D_AGREEMENT_PERCENT: u64 = 85;
/// The allowed drift between the fitted frame's aspect ratio and the uploaded design's.
const MIN_ASPECT_RATIO: f64 = 0.65;
const MAX_ASPECT_RATIO: f64 = 1.55;
/// The deviation required before a print area is refined with another probe.
const RATIO_CHANGE_THRESHOLD: f64 = 1.05;
/// Within this relative tolerance a 2:1 or 1:2 probe already matches the exact print ratio.
const EXACT_RATIO_TOLERANCE: f64 = 0.03;
const MAX_PROBED_ASPECT_RATIO: f64 = 6.0;
const MIN_DESIGN_SHORT_EDGE: u32 = 100;
const MIN_BOX_PERCENT: f64 = 2.0;
const MIN_FILL_PERCENT: u64 = 97;
/// The database bounds of the frame: up to 400 % wide or tall, origin at least -300 %.
const MAX_FRAME_HUNDREDTHS: i64 = 40_000;
const MIN_ORIGIN_HUNDREDTHS: i64 = -30_000;
/// The mask is stretched over the frame by the browser; 256 px keep a round edge smooth, and 16
/// shades of alpha keep it near 2 kB.
const MASK_EDGE_PIXELS: usize = 256;
const MASK_SHADES: u8 = 16;

#[derive(Clone, Copy)]
struct Transition {
    u: f64,
    polarity: i8,
}

fn transitions() -> [Transition; 8] {
    let mut transitions = [Transition { u: 0.0, polarity: 1 }; 8];
    let mut accumulated = 0;
    for (index, transition) in transitions.iter_mut().enumerate() {
        accumulated += RULER_WIDTHS[index];
        *transition = Transition {
            u: f64::from(accumulated) / f64::from(RULER_TOTAL),
            polarity: if index % 2 == 0 { 1 } else { -1 },
        };
    }
    transitions
}

/// The ruler's sign at a normalised coordinate in `[0, 1]`.
fn ruler_sign(t: f64) -> i8 {
    let scaled = t * f64::from(RULER_TOTAL);
    let mut accumulated = 0;
    for (index, width) in RULER_WIDTHS.iter().enumerate() {
        accumulated += width;
        if scaled < f64::from(accumulated) || index == RULER_WIDTHS.len() - 1 {
            return if index % 2 == 0 { -1 } else { 1 };
        }
    }
    -1
}

/// Pixel dimensions of a design of `ratio = width / height` whose longest edge is `max_edge`.
fn dimensions_for_aspect_ratio(ratio: f64, max_edge: u32) -> (u32, u32) {
    let ratio = if ratio.is_finite() && ratio > 0.0 { ratio } else { 1.0 };
    let ratio = ratio.clamp(1.0 / MAX_PROBED_ASPECT_RATIO, MAX_PROBED_ASPECT_RATIO);
    let edge = f64::from(max_edge);
    if ratio >= 1.0 {
        (max_edge, MIN_DESIGN_SHORT_EDGE.max((edge / ratio).round() as u32))
    } else {
        (MIN_DESIGN_SHORT_EDGE.max((edge * ratio).round() as u32), max_edge)
    }
}

struct DesignSpec {
    width: u32,
    height: u32,
}

/// The design size from the product type's print area for `side` and its required DPI, so large
/// or high-DPI products and posters that reject square designs accept the pair on the first try.
fn design_spec(product_type: &ProductType, side: &str) -> Option<DesignSpec> {
    let area = product_type
        .print_areas
        .iter()
        .find(|area| area.view.to_uppercase() == side)
        .or_else(|| product_type.print_areas.first())?;
    let positive = |value: Option<f64>| value.filter(|value| *value > 0.0);
    let width_mm = positive(area.width_mm).or_else(|| positive(area.width_inch).map(|inch| inch * 25.4))?;
    let height_mm = positive(area.height_mm).or_else(|| positive(area.height_inch).map(|inch| inch * 25.4))?;
    let width_inch = positive(area.width_inch).unwrap_or(width_mm / 25.4);
    let height_inch = positive(area.height_inch).unwrap_or(height_mm / 25.4);
    let dpi = product_type
        .print_type
        .iter()
        .filter_map(|print_type| print_type.dpi)
        .filter(|dpi| dpi.is_finite() && *dpi > 0.0)
        .fold(0.0, f64::max);
    let dpi = if dpi > 0.0 { dpi } else { DEFAULT_PRINT_DPI };
    let required_edge = (width_inch.max(height_inch) * dpi * DPI_SAFETY_MARGIN).ceil() as u32;
    let max_edge = if required_edge > CALIBRATION_EDGE_PIXELS {
        MAX_LARGE_CALIBRATION_EDGE.min(required_edge.div_ceil(50) * 50)
    } else {
        CALIBRATION_EDGE_PIXELS
    };
    let (width, height) = dimensions_for_aspect_ratio(width_mm / height_mm, max_edge);

    Some(DesignSpec { width, height })
}

/// The complementary design pair at `width × height`, built from the 13 × 13 unit grid with
/// nearest-neighbour upscaling and written as 2-bit paletted PNGs of a few kilobytes.
fn design_pngs(width: u32, height: u32) -> (Vec<u8>, Vec<u8>) {
    let grid =
        |extent: u32, at: u32| ((2 * u64::from(at) + 1) * u64::from(RULER_TOTAL) / (2 * u64::from(extent))) as u32;
    let positive = |cell: u32| ruler_sign((f64::from(cell) + 0.5) / f64::from(RULER_TOTAL)) == 1;
    let row_bytes = (width as usize).div_ceil(4);
    let columns: Vec<bool> = (0..width).map(|x| positive(grid(width, x))).collect();
    let rows: Vec<bool> = (0..height).map(|y| positive(grid(height, y))).collect();
    let build = |variant_a: bool| {
        let mut data = vec![0u8; row_bytes * height as usize];
        for (y, &blue_positive) in rows.iter().enumerate() {
            let row = &mut data[y * row_bytes..(y + 1) * row_bytes];
            for (x, &green_positive) in columns.iter().enumerate() {
                let green = u8::from(green_positive == variant_a);
                let blue = u8::from(blue_positive == variant_a);
                row[x / 4] |= ((green << 1) | blue) << (6 - 2 * (x % 4));
            }
        }
        let red = if variant_a { 0 } else { 255 };
        let palette = [red, 0, 0, red, 0, 255, red, 255, 0, red, 255, 255];
        encode_indexed(width, height, png::BitDepth::Two, &palette, None, &data)
    };

    (build(true), build(false))
}

fn encode_indexed(
    width: u32,
    height: u32,
    depth: png::BitDepth,
    palette: &[u8],
    trns: Option<&[u8]>,
    data: &[u8],
) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(depth);
    encoder.set_palette(palette.to_vec());
    if let Some(trns) = trns {
        encoder.set_trns(trns.to_vec());
    }
    let mut writer = encoder.write_header().expect("a PNG header is written into memory");
    writer.write_image_data(data).expect("PNG data is written into memory");
    writer.finish().expect("a PNG is finished in memory");
    bytes
}

/// Why a preview pair yielded no frame; the names travel into the sync report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasurementFailure {
    UnreadableImage,
    NoPrintArea,
    DistortedPrint,
    OutsidePicture,
}

impl MeasurementFailure {
    fn code(self) -> &'static str {
        match self {
            Self::UnreadableImage => "UNREADABLE_IMAGE",
            Self::NoPrintArea => "NO_PRINT_AREA",
            Self::DistortedPrint => "DISTORTED_PRINT",
            Self::OutsidePicture => "OUTSIDE_PICTURE",
        }
    }
}

/// A measured frame in hundredths of a percent of the preview, which is how the columns store it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHundredths {
    pub left: i64,
    pub top: i64,
    pub width: i64,
    pub height: i64,
}

impl FrameHundredths {
    pub fn print_frame(self) -> PrintFrame {
        let percent = |hundredths: i64| (Decimal::from(hundredths) / Decimal::from(100)).with_scale(2);
        PrintFrame {
            left_pct: percent(self.left),
            top_pct: percent(self.top),
            width_pct: percent(self.width),
            height_pct: percent(self.height),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Measurement {
    pub frame: FrameHundredths,
    /// The visible part of the frame as a PNG data URL, or `None` when all of it is visible.
    pub mask: Option<String>,
    pub visible_pixels: u64,
    /// The bounding box of the visible pixels, in percent of the preview.
    visible_width_pct: f64,
    visible_height_pct: f64,
}

/// Measures where the full design lies in a preview pair and which part of it the product shows.
/// `expected_aspect_ratio` is the design's `width / height`, used to reject warped renders.
pub fn measure_print_frame(
    preview_a: &[u8],
    preview_b: &[u8],
    expected_aspect_ratio: f64,
) -> Result<Measurement, MeasurementFailure> {
    let (width, height, pixels_a) = rgba_of(preview_a).ok_or(MeasurementFailure::UnreadableImage)?;
    let (width_b, height_b, pixels_b) = rgba_of(preview_b).ok_or(MeasurementFailure::UnreadableImage)?;
    if width == 0 || height == 0 || width_b != width || height_b != height {
        return Err(MeasurementFailure::UnreadableImage);
    }

    let total = width * height;
    let mut d_g = vec![0f32; total];
    let mut d_b = vec![0f32; total];
    let mut signal = vec![0f32; total];
    let mut raw_visible = vec![false; total];
    for index in 0..total {
        let a = &pixels_a[index * 4..index * 4 + 4];
        let b = &pixels_b[index * 4..index * 4 + 4];
        // Premultiplied, so transparent pixels always compare equal.
        let alpha_a = f32::from(a[3]) / 255.0;
        let alpha_b = f32::from(b[3]) / 255.0;
        let red = f32::from(b[0]) * alpha_b - f32::from(a[0]) * alpha_a;
        let green = f32::from(a[1]) * alpha_a - f32::from(b[1]) * alpha_b;
        let blue = f32::from(a[2]) * alpha_a - f32::from(b[2]) * alpha_b;
        d_g[index] = green;
        d_b[index] = blue;
        let magnitude = red.max(0.0).max(green.abs()).max(blue.abs());
        signal[index] = magnitude;
        raw_visible[index] = magnitude > MIN_SIGNAL;
    }

    // Isolated single-pixel specks are noise; every real feature has a neighbour.
    let mut visible = vec![false; total];
    let mut total_visible = 0u64;
    for y in 0..height {
        for x in 0..width {
            if raw_visible[y * width + x] && has_visible_neighbour(&raw_visible, width, height, x, y) {
                visible[y * width + x] = true;
                total_visible += 1;
            }
        }
    }
    if (total_visible as f64) * 10_000.0 < MIN_BOX_PERCENT * MIN_BOX_PERCENT * total as f64 {
        return Err(MeasurementFailure::NoPrintArea);
    }

    let mut sig_x = vec![0f64; width];
    let mut den_x = vec![0f64; width];
    let mut weight_x = vec![0f64; width];
    let mut sig_y = vec![0f64; height];
    let mut den_y = vec![0f64; height];
    let mut weight_y = vec![0f64; height];
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if !visible[index] {
                continue;
            }
            let (g, b, m) = (f64::from(d_g[index]), f64::from(d_b[index]), f64::from(signal[index]));
            sig_x[x] += g;
            den_x[x] += g.abs().max(m);
            weight_x[x] += 1.0;
            sig_y[y] += b;
            den_y[y] += b.abs().max(m);
            weight_y[y] += 1.0;
        }
    }
    for (value, den) in sig_x.iter_mut().zip(&den_x).chain(sig_y.iter_mut().zip(&den_y)) {
        if *den > 0.0 {
            *value /= den;
        }
    }

    let (left, frame_width) = decode_axis(&sig_x, &weight_x)?;
    let (top, frame_height) = decode_axis(&sig_y, &weight_y)?;
    let (right, bottom) = (left + frame_width, top + frame_height);
    let (width_f, height_f) = (width as f64, height as f64);

    if frame_width * 100.0 < MIN_BOX_PERCENT * width_f || frame_height * 100.0 < MIN_BOX_PERCENT * height_f {
        return Err(MeasurementFailure::NoPrintArea);
    }
    let measured_aspect = (frame_width / width_f) / (frame_height / height_f);
    let drift = measured_aspect / expected_aspect_ratio;
    if !(MIN_ASPECT_RATIO..=MAX_ASPECT_RATIO).contains(&drift) {
        return Err(MeasurementFailure::DistortedPrint);
    }

    let hundredths = |pixel: f64, edge: f64| (pixel * 10_000.0 / edge).round() as i64;
    let left_pct = hundredths(left, width_f);
    let top_pct = hundredths(top, height_f);
    let right_pct = hundredths(right, width_f);
    let bottom_pct = hundredths(bottom, height_f);
    let width_pct = right_pct - left_pct;
    let height_pct = bottom_pct - top_pct;
    if width_pct <= 0
        || height_pct <= 0
        || width_pct > MAX_FRAME_HUNDREDTHS
        || height_pct > MAX_FRAME_HUNDREDTHS
        || left_pct < MIN_ORIGIN_HUNDREDTHS
        || top_pct < MIN_ORIGIN_HUNDREDTHS
        || left_pct >= 10_000
        || top_pct >= 10_000
        || right_pct <= 0
        || bottom_pct <= 0
    {
        return Err(MeasurementFailure::OutsidePicture);
    }

    let frame = Frame {
        left,
        top,
        width: frame_width,
        height: frame_height,
    };
    if !verify_in_2d(&visible, &d_g, &d_b, width, height, total_visible, frame) {
        return Err(MeasurementFailure::DistortedPrint);
    }

    let (box_left, box_top) = (left.round() as i64, top.round() as i64);
    let box_width = right.round() as i64 - box_left;
    let box_height = bottom.round() as i64 - box_top;
    if box_width <= 0 || box_height <= 0 {
        return Err(MeasurementFailure::NoPrintArea);
    }
    let (box_width, box_height) = (box_width as usize, box_height as usize);
    let mut mask_alpha = vec![0u8; box_width * box_height];
    let mut visible_pixels = 0u64;
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (width, 0, height, 0);
    for y in 0..box_height {
        let Ok(source_y) = usize::try_from(box_top + y as i64) else {
            continue;
        };
        if source_y >= height {
            continue;
        }
        for x in 0..box_width {
            let Ok(source_x) = usize::try_from(box_left + x as i64) else {
                continue;
            };
            if source_x >= width || !visible[source_y * width + source_x] {
                continue;
            }
            let alpha = boundary_aware_alpha(&visible, &signal, width, height, source_x, source_y);
            mask_alpha[y * box_width + x] = alpha;
            if alpha >= 128 {
                visible_pixels += 1;
                min_x = min_x.min(source_x);
                max_x = max_x.max(source_x);
                min_y = min_y.min(source_y);
                max_y = max_y.max(source_y);
            }
        }
    }
    if visible_pixels == 0 {
        return Err(MeasurementFailure::NoPrintArea);
    }

    let wholly_inside = left_pct >= 0 && top_pct >= 0 && right_pct <= 10_000 && bottom_pct <= 10_000;
    let mostly_filled = visible_pixels * 100 >= MIN_FILL_PERCENT * (box_width * box_height) as u64;
    let mask = (!(wholly_inside && mostly_filled)).then(|| mask_data_url(&mask_alpha, box_width, box_height));

    Ok(Measurement {
        frame: FrameHundredths {
            left: left_pct,
            top: top_pct,
            width: width_pct,
            height: height_pct,
        },
        mask,
        visible_pixels,
        visible_width_pct: (max_x - min_x + 1) as f64 * 100.0 / width_f,
        visible_height_pct: (max_y - min_y + 1) as f64 * 100.0 / height_f,
    })
}

/// A PNG as width, height and RGBA bytes, whatever colour type and depth it was written with.
fn rgba_of(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    let pixels = &buffer[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[l, a]| [l, l, l, a])
            .collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|&p| [p, p, p, 255]).collect(),
        png::ColorType::Indexed => return None,
    };

    Some((info.width as usize, info.height as usize, rgba))
}

fn has_visible_neighbour(visible: &[bool], width: usize, height: usize, x: usize, y: usize) -> bool {
    (y.saturating_sub(1)..=(y + 1).min(height - 1)).any(|ny| {
        (x.saturating_sub(1)..=(x + 1).min(width - 1)).any(|nx| (nx != x || ny != y) && visible[ny * width + nx])
    })
}

/// Interior pixels stay fully opaque even across dark folds; only boundary pixels get an alpha
/// scaled to their local signal, which smooths the edge.
fn boundary_aware_alpha(visible: &[bool], signal: &[f32], width: usize, height: usize, x: usize, y: usize) -> u8 {
    let interior = x > 0
        && x < width - 1
        && y > 0
        && y < height - 1
        && visible[y * width + x - 1]
        && visible[y * width + x + 1]
        && visible[(y - 1) * width + x]
        && visible[(y + 1) * width + x];
    if interior {
        return 255;
    }
    let mut local_max = signal[y * width + x];
    for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
        for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
            local_max = local_max.max(signal[ny * width + nx]);
        }
    }
    if local_max <= 0.0 {
        return 255;
    }

    (signal[y * width + x] / local_max * 255.0).round().clamp(1.0, 255.0) as u8
}

/// The alpha mask stretched to a square by area averaging, as a 16-shade paletted PNG data URL.
fn mask_data_url(alpha: &[u8], width: usize, height: usize) -> String {
    let edge = MASK_EDGE_PIXELS;
    let span = |at: usize, extent: usize| {
        let start = at * extent / edge;
        let end = ((at + 1) * extent).div_ceil(edge).max(start + 1).min(extent);
        start..end
    };
    let mut data = vec![0u8; edge * edge / 2];
    for ty in 0..edge {
        for tx in 0..edge {
            let (rows, columns) = (span(ty, height), span(tx, width));
            let count = rows.len() * columns.len();
            let sum: usize = rows
                .flat_map(|y| columns.clone().map(move |x| usize::from(alpha[y * width + x])))
                .sum();
            let shade = ((sum as f64 / count as f64) * f64::from(MASK_SHADES - 1) / 255.0).round() as u8;
            data[(ty * edge + tx) / 2] |= shade << if tx % 2 == 0 { 4 } else { 0 };
        }
    }
    let palette = vec![0u8; usize::from(MASK_SHADES) * 3];
    let trns: Vec<u8> = (0..MASK_SHADES)
        .map(|shade| shade * (255 / (MASK_SHADES - 1)))
        .collect();
    let png = encode_indexed(
        edge as u32,
        edge as u32,
        png::BitDepth::Four,
        &palette,
        Some(&trns),
        &data,
    );

    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    )
}

#[derive(Clone, Copy)]
struct Frame {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

/// Finds sub-pixel zero crossings of the 1D ruler profile, aligns pairs of crossings with the known
/// transitions, scores every candidate across all columns or rows, and refines the winner by
/// ordinary least squares over all transitions it matches. Answers the frame's start and span.
fn decode_axis(profile: &[f64], weights: &[f64]) -> Result<(f64, f64), MeasurementFailure> {
    let length = profile.len();
    let max_weight = weights.iter().copied().fold(0.0, f64::max);
    if max_weight == 0.0 {
        return Err(MeasurementFailure::DistortedPrint);
    }
    let min_weight = (max_weight * 0.1).floor().clamp(1.0, 3.0);

    let mut crossings: Vec<(f64, i8)> = Vec::new();
    let mut last_sign = 0i8;
    let mut last_index = 0usize;
    for i in 0..length {
        if weights[i] < min_weight || profile[i].abs() < MIN_SOLID_PROFILE {
            continue;
        }
        let sign: i8 = if profile[i] > 0.0 { 1 } else { -1 };
        if last_sign != 0 && sign != last_sign && i - last_index <= MAX_CROSSING_GAP {
            let mut position = (last_index + i) as f64 / 2.0 + 0.5;
            for k in last_index..i {
                let (v0, v1) = (profile[k], profile[k + 1]);
                if (v0 <= 0.0 && v1 >= 0.0) || (v0 >= 0.0 && v1 <= 0.0) {
                    let denominator = v1 - v0;
                    position = if denominator.abs() > 1e-6 {
                        k as f64 + 0.5 - v0 / denominator
                    } else {
                        k as f64 + 0.5
                    };
                    break;
                }
            }
            crossings.push((position, sign));
        }
        last_sign = sign;
        last_index = i;
    }
    if crossings.len() < 2 {
        return Err(MeasurementFailure::DistortedPrint);
    }

    let transitions = transitions();
    let mut best: Option<(f64, f64, f64)> = None;
    for (i, &(position_i, polarity_i)) in crossings.iter().enumerate() {
        for &(position_j, polarity_j) in &crossings[i + 1..] {
            if position_j - position_i < MIN_CROSSING_SEPARATION {
                continue;
            }
            for (a, transition_a) in transitions.iter().enumerate() {
                if transition_a.polarity != polarity_i {
                    continue;
                }
                for transition_b in &transitions[a + 1..] {
                    if transition_b.polarity != polarity_j {
                        continue;
                    }
                    let span = (position_j - position_i) / (transition_b.u - transition_a.u);
                    if span * 100.0 < MIN_BOX_PERCENT * length as f64 || span > length as f64 * 4.0 {
                        continue;
                    }
                    let start = position_i - transition_a.u * span;
                    let score = score_axis_candidate(profile, weights, min_weight, start, span);
                    if best.is_none_or(|(_, _, best_score)| score > best_score) {
                        best = Some((start, span, score));
                    }
                }
            }
        }
    }
    let Some((best_start, best_span, _)) = best.filter(|&(_, _, score)| score >= MIN_AXIS_SCORE) else {
        return Err(MeasurementFailure::DistortedPrint);
    };

    let tolerance = (best_span * 0.025).max(3.0);
    let inliers: Vec<(f64, f64)> = transitions
        .iter()
        .filter_map(|transition| {
            let predicted = best_start + transition.u * best_span;
            crossings
                .iter()
                .filter(|&&(_, polarity)| polarity == transition.polarity)
                .map(|&(position, _)| (position, (position - predicted).abs()))
                .filter(|&(_, error)| error <= tolerance)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(position, _)| (transition.u, position))
        })
        .collect();
    if inliers.len() < 2 {
        return Err(MeasurementFailure::DistortedPrint);
    }
    let count = inliers.len() as f64;
    let mean_u = inliers.iter().map(|&(u, _)| u).sum::<f64>() / count;
    let mean_x = inliers.iter().map(|&(_, x)| x).sum::<f64>() / count;
    let s_uu: f64 = inliers.iter().map(|&(u, _)| (u - mean_u).powi(2)).sum();
    let s_ux: f64 = inliers.iter().map(|&(u, x)| (u - mean_u) * (x - mean_x)).sum();
    if s_uu <= 0.0 {
        return Err(MeasurementFailure::DistortedPrint);
    }
    let span = s_ux / s_uu;

    Ok((mean_x - span * mean_u, span))
}

fn near_transition(center: f64, start: f64, span: f64, margin: f64) -> bool {
    transitions()
        .iter()
        .any(|transition| (center - (start + transition.u * span)).abs() < margin)
}

fn score_axis_candidate(profile: &[f64], weights: &[f64], min_weight: f64, start: f64, span: f64) -> f64 {
    let mut numerator = 0.0;
    let mut denominator = 0.0;
    let edge_margin = (span * 0.01).max(1.5);
    for (i, (&value, &weight)) in profile.iter().zip(weights).enumerate() {
        if weight < min_weight {
            continue;
        }
        let center = i as f64 + 0.5;
        let t = (center - start) / span;
        if !(0.0..=1.0).contains(&t) {
            denominator += weight;
            continue;
        }
        if near_transition(center, start, span, edge_margin) {
            continue;
        }
        numerator += weight * value * f64::from(ruler_sign(t));
        denominator += weight;
    }

    if denominator == 0.0 {
        -1.0
    } else {
        numerator / denominator
    }
}

/// Checks that the 1D fits hold across the 2D visible surface: nearly all visible pixels lie inside
/// the frame, and away from stripe transitions both channels match the predicted ruler signs. This
/// catches rotated, curved or warped mockups.
fn verify_in_2d(
    visible: &[bool],
    d_g: &[f32],
    d_b: &[f32],
    width: usize,
    height: usize,
    total_visible: u64,
    frame: Frame,
) -> bool {
    let bound_margin = 3.0;
    let expected = |extent: usize, start: f64, span: f64| -> Vec<i8> {
        let margin = (span * 0.012).max(1.5);
        (0..extent)
            .map(|i| {
                let center = i as f64 + 0.5;
                if center < start || center > start + span || near_transition(center, start, span, margin) {
                    0
                } else {
                    ruler_sign((center - start) / span)
                }
            })
            .collect()
    };
    let expected_x = expected(width, frame.left, frame.width);
    let expected_y = expected(height, frame.top, frame.height);

    let (mut inside, mut checked, mut matched) = (0u64, 0u64, 0u64);
    for (y, &ey) in expected_y.iter().enumerate() {
        let center_y = y as f64 + 0.5;
        let in_y = center_y >= frame.top - bound_margin && center_y <= frame.top + frame.height + bound_margin;
        for (x, &ex) in expected_x.iter().enumerate() {
            let index = y * width + x;
            if !visible[index] {
                continue;
            }
            let center_x = x as f64 + 0.5;
            if in_y && center_x >= frame.left - bound_margin && center_x <= frame.left + frame.width + bound_margin {
                inside += 1;
            }
            if ex == 0 || ey == 0 {
                continue;
            }
            checked += 1;
            if d_g[index] * f32::from(ex) > 0.0 && d_b[index] * f32::from(ey) > 0.0 {
                matched += 1;
            }
        }
    }

    inside * 100 >= MIN_CONTAINMENT_PERCENT * total_visible
        && checked > 0
        && matched * 100 >= MIN_2D_AGREEMENT_PERCENT * checked
}

/// What one product type's calibration came to. `Failed` is a measurement: the partner answered and
/// the type cannot be measured, so the article is written without a frame. `Unavailable` is
/// transport: nothing is known, and the article is skipped. The detail is in the shop's own words.
#[derive(Clone, Debug)]
pub enum Calibration {
    Measured {
        hotspot: String,
        frame: FrameHundredths,
        mask: Option<String>,
    },
    Failed(String),
    Unavailable(String),
}

#[derive(Clone)]
struct UploadedDesigns {
    a: String,
    b: String,
    width: u32,
    height: u32,
}

impl UploadedDesigns {
    fn aspect_ratio(&self) -> f64 {
        f64::from(self.width) / f64::from(self.height)
    }
}

#[derive(Clone)]
struct Attempt {
    hotspot: String,
    measurement: Measurement,
    aspect_ratio: f64,
    max_edge: u32,
}

enum Outcome<T> {
    Done(T),
    Failed(String),
    Unavailable(String),
}

/// The calibration half of one sync run, living exactly as long as the run. A design pair is
/// uploaded at most once per size, and every product type is measured once, on its first article.
/// Only answers are cached, so one transport hiccup costs one article.
pub struct Calibrator<'a> {
    api: &'a SpodApi,
    uploaded: HashMap<(u32, u32), UploadedDesigns>,
    views: HashMap<i64, Views>,
    product_types: HashMap<i64, Option<ProductType>>,
    calibrations: HashMap<i64, Calibration>,
}

impl<'a> Calibrator<'a> {
    pub fn new(api: &'a SpodApi) -> Self {
        Self {
            api,
            uploaded: HashMap::new(),
            views: HashMap::new(),
            product_types: HashMap::new(),
            calibrations: HashMap::new(),
        }
    }

    /// The blank primary-view mockup of one colour, or `None` when the views answer none.
    pub async fn mockup_url(&mut self, product_type_id: i64, appearance_id: i64) -> Option<String> {
        let views = self.views_of(product_type_id).await.ok()?;
        let view = primary_view(views)?;
        view.images
            .iter()
            .find(|image| image.appearance_id == appearance_id.to_string())
            .map(|image| image.image.clone())
    }

    /// The hotspot, frame and mask of a product type, measured once per run on an available colour
    /// of its primary view; they are the same on every colour.
    pub async fn calibrate(&mut self, product_type_id: i64, appearance_id: i64) -> Calibration {
        if let Some(calibration) = self.calibrations.get(&product_type_id) {
            return calibration.clone();
        }
        let calibration = self.measure(product_type_id, appearance_id).await;
        if !matches!(calibration, Calibration::Unavailable(_)) {
            self.calibrations.insert(product_type_id, calibration.clone());
        }
        calibration
    }

    async fn views_of(&mut self, product_type_id: i64) -> SpodResult<&Views> {
        if !self.views.contains_key(&product_type_id) {
            let views = self.api.views(product_type_id).await?;
            self.views.insert(product_type_id, views);
        }
        Ok(&self.views[&product_type_id])
    }

    /// Best effort: only definitive answers are cached, so a transient error does not poison later
    /// articles of the run.
    async fn product_type_of(&mut self, product_type_id: i64) -> Option<ProductType> {
        if let Some(cached) = self.product_types.get(&product_type_id) {
            return cached.clone();
        }
        match self.api.product_type(product_type_id).await {
            Ok(product_type) => {
                self.product_types.insert(product_type_id, Some(product_type.clone()));
                Some(product_type)
            }
            Err(SpodError::Refused) => {
                self.product_types.insert(product_type_id, None);
                None
            }
            Err(_) => None,
        }
    }

    async fn designs_for(&mut self, width: u32, height: u32) -> SpodResult<UploadedDesigns> {
        if let Some(uploaded) = self.uploaded.get(&(width, height)) {
            return Ok(uploaded.clone());
        }
        let (png_a, png_b) = design_pngs(width, height);
        let name = |variant: &str| {
            if (width, height) == (CALIBRATION_EDGE_PIXELS, CALIBRATION_EDGE_PIXELS) {
                format!("calibration-1x1-{variant}.png")
            } else {
                format!("calibration-{width}x{height}-{variant}.png")
            }
        };
        let a = self.api.upload_design(&name("a"), png_a).await?;
        let b = self.api.upload_design(&name("b"), png_b).await?;
        let uploaded = UploadedDesigns { a, b, width, height };
        self.uploaded.insert((width, height), uploaded.clone());
        Ok(uploaded)
    }

    /// Renders one design on `hotspot` and downloads the view's preview as PNG.
    async fn render(
        &self,
        product_type_id: i64,
        appearance_id: &str,
        view: &View,
        design_id: &str,
        hotspot: &str,
    ) -> Outcome<Vec<u8>> {
        let request = PreviewRequest {
            configurations: vec![PreviewConfiguration {
                design_id: design_id.to_owned(),
                hotspot: hotspot.to_owned(),
            }],
            appearance_id: appearance_id.to_owned(),
            width: PREVIEW_EDGE_PIXELS,
            height: PREVIEW_EDGE_PIXELS,
        };
        let previews = match self.api.previews(product_type_id, &request).await {
            Ok(previews) => previews,
            Err(error) => return Outcome::Unavailable(format!("{hotspot} previews: {error}")),
        };
        let Some(image) = previews.images.iter().find(|image| image.view_id == view.id) else {
            return Outcome::Failed(format!("{hotspot}: {}", SpodError::ProviderAnswerUnreadable));
        };
        // Previews come as WebP unless the URL asks for PNG.
        match download(&format!("{},mediaType=png", image.url), self.api.timeout_seconds).await {
            Ok(download) => Outcome::Done(download.bytes),
            Err(error) => Outcome::Unavailable(format!("{hotspot} preview download: {error}")),
        }
    }

    /// One hotspot rendered with both complementary designs and measured against each other.
    async fn preview(
        &self,
        product_type_id: i64,
        appearance_id: &str,
        view: &View,
        designs: &UploadedDesigns,
        hotspot: &str,
    ) -> Outcome<Attempt> {
        let a = match self
            .render(product_type_id, appearance_id, view, &designs.a, hotspot)
            .await
        {
            Outcome::Done(bytes) => bytes,
            Outcome::Failed(detail) => return Outcome::Failed(detail),
            Outcome::Unavailable(detail) => return Outcome::Unavailable(detail),
        };
        let b = match self
            .render(product_type_id, appearance_id, view, &designs.b, hotspot)
            .await
        {
            Outcome::Done(bytes) => bytes,
            Outcome::Failed(detail) => return Outcome::Failed(detail),
            Outcome::Unavailable(detail) => return Outcome::Unavailable(detail),
        };
        match measure_print_frame(&a, &b, designs.aspect_ratio()) {
            Ok(measurement) => Outcome::Done(Attempt {
                hotspot: hotspot.to_owned(),
                measurement,
                aspect_ratio: designs.aspect_ratio(),
                max_edge: designs.width.max(designs.height),
            }),
            Err(failure) => Outcome::Failed(format!("{hotspot}: {}", failure.code())),
        }
    }

    /// A best-effort probe of `hotspot` at another aspect ratio. `None` whenever the partner rejects
    /// the size or the preview cannot be measured, so a probe can only improve on the baseline.
    async fn probe(
        &mut self,
        product_type_id: i64,
        appearance_id: &str,
        view: &View,
        hotspot: &str,
        ratio: f64,
        max_edge: u32,
    ) -> Option<Attempt> {
        let (width, height) = dimensions_for_aspect_ratio(ratio, max_edge);
        let designs = self.designs_for(width, height).await.ok()?;
        let available = self.api.available_hotspots(product_type_id, &designs.a).await.ok()?;
        if !available.iter().any(|name| name == hotspot) {
            return None;
        }
        match self
            .preview(product_type_id, appearance_id, view, &designs, hotspot)
            .await
        {
            Outcome::Done(attempt) => Some(attempt),
            _ => None,
        }
    }

    /// Finds the true aspect ratio of the winning hotspot when its print area is not square:
    /// - A clipped all-over print (with a mask) reveals its visible ratio; when that deviates, it is
    ///   measured again at that ratio and kept when it shows the same area with less wasted bleed.
    /// - An unmasked hotspot not sized from the product type's print area is probed at 2:1 / 3:1 or
    ///   1:2 / 1:3 to find the longer side, then measured once at the exact ratio.
    async fn refine_aspect_ratio(
        &mut self,
        product_type_id: i64,
        appearance_id: &str,
        view: &View,
        winner: Attempt,
        sized_from_print_area: bool,
    ) -> Attempt {
        let hotspot = winner.hotspot.clone();
        let max_edge = winner.max_edge;
        let base = &winner.measurement;

        if base.mask.is_some() {
            let visible_ratio = base.visible_width_pct / base.visible_height_pct;
            let change = visible_ratio / winner.aspect_ratio;
            if (1.0 / RATIO_CHANGE_THRESHOLD..=RATIO_CHANGE_THRESHOLD).contains(&change) {
                return winner;
            }
            let Some(refined) = self
                .probe(product_type_id, appearance_id, view, &hotspot, visible_ratio, max_edge)
                .await
            else {
                return winner;
            };
            let keeps_coverage = refined.measurement.visible_pixels as f64 >= base.visible_pixels as f64 * 0.95;
            let improves = refined.measurement.visible_pixels > base.visible_pixels
                || (keeps_coverage && visible_fill(&refined.measurement) > visible_fill(base) * 1.03);
            return if improves { refined } else { winner };
        }
        if sized_from_print_area {
            return winner;
        }

        let base_width = base.frame.width as f64;
        let base_height = base.frame.height as f64;
        let width_of = |attempt: &Attempt| attempt.measurement.frame.width as f64;
        let height_of = |attempt: &Attempt| attempt.measurement.frame.height as f64;

        // Landscape: 2:1, escalating to 3:1 when 2:1 still touches top and bottom.
        if let Some(wide) = self
            .probe(product_type_id, appearance_id, view, &hotspot, 2.0, max_edge)
            .await
            && width_of(&wide) > base_width * RATIO_CHANGE_THRESHOLD
        {
            let mut best_wide = wide;
            if height_of(&best_wide) >= base_height * 0.97
                && let Some(wide3) = self
                    .probe(product_type_id, appearance_id, view, &hotspot, 3.0, max_edge)
                    .await
                && width_of(&wide3) > width_of(&best_wide) * RATIO_CHANGE_THRESHOLD
            {
                best_wide = wide3;
            }
            let target = width_of(&best_wide) / base_height;
            let exact = self
                .exact_probe(product_type_id, appearance_id, view, &hotspot, target, &best_wide)
                .await;
            return best_of(winner, [Some(best_wide), exact]);
        }

        // Portrait: 1:2, escalating to 1:3 when 1:2 still touches left and right.
        if let Some(tall) = self
            .probe(product_type_id, appearance_id, view, &hotspot, 0.5, max_edge)
            .await
            && height_of(&tall) > base_height * RATIO_CHANGE_THRESHOLD
        {
            let mut best_tall = tall;
            if width_of(&best_tall) >= base_width * 0.97
                && let Some(tall3) = self
                    .probe(product_type_id, appearance_id, view, &hotspot, 1.0 / 3.0, max_edge)
                    .await
                && height_of(&tall3) > height_of(&best_tall) * RATIO_CHANGE_THRESHOLD
            {
                best_tall = tall3;
            }
            let target = base_width / height_of(&best_tall);
            let exact = self
                .exact_probe(product_type_id, appearance_id, view, &hotspot, target, &best_tall)
                .await;
            return best_of(winner, [Some(best_tall), exact]);
        }

        winner
    }

    async fn exact_probe(
        &mut self,
        product_type_id: i64,
        appearance_id: &str,
        view: &View,
        hotspot: &str,
        target: f64,
        probed: &Attempt,
    ) -> Option<Attempt> {
        if (target - probed.aspect_ratio).abs() / probed.aspect_ratio <= EXACT_RATIO_TOLERANCE {
            return None;
        }
        self.probe(product_type_id, appearance_id, view, hotspot, target, probed.max_edge)
            .await
    }

    /// Measures every accepted hotspot of the primary view with a design pair sized from the product
    /// type's print area, or 4000 × 4000 when that is absent or rejected. The hotspot showing the
    /// most printed pixels wins; a tie goes to the first in the view's order.
    async fn measure(&mut self, product_type_id: i64, appearance_id: i64) -> Calibration {
        let view = match self.views_of(product_type_id).await {
            Ok(views) => match primary_view(views) {
                Some(view) => view.clone(),
                None => return Calibration::Failed("NO_FRONT_VIEW".into()),
            },
            Err(error) => return Calibration::Unavailable(format!("views: {error}")),
        };
        let spec = match self.product_type_of(product_type_id).await {
            Some(product_type) => design_spec(&product_type, view_side_of(&view)),
            None => None,
        };

        let standard = (CALIBRATION_EDGE_PIXELS, CALIBRATION_EDGE_PIXELS);
        let mut sized_from_print_area = false;
        let (designs, candidates) = match spec {
            Some(spec) => match self.candidates(product_type_id, &view, spec.width, spec.height).await {
                Outcome::Done((designs, candidates)) if !candidates.is_empty() => {
                    sized_from_print_area = true;
                    (designs, candidates)
                }
                Outcome::Done(ready) if (spec.width, spec.height) == standard => ready,
                Outcome::Done(_) => match self.candidates(product_type_id, &view, standard.0, standard.1).await {
                    Outcome::Done(ready) => ready,
                    Outcome::Failed(detail) | Outcome::Unavailable(detail) => return Calibration::Unavailable(detail),
                },
                Outcome::Failed(detail) | Outcome::Unavailable(detail) => return Calibration::Unavailable(detail),
            },
            None => match self.candidates(product_type_id, &view, standard.0, standard.1).await {
                Outcome::Done(ready) => ready,
                Outcome::Failed(detail) | Outcome::Unavailable(detail) => return Calibration::Unavailable(detail),
            },
        };
        if candidates.is_empty() {
            return Calibration::Failed("NO_PRINTABLE_HOTSPOT".into());
        }

        // The article's colour when the view shows it, otherwise any colour the view offers, so one
        // colour without a mockup cannot fail the whole product type.
        let wanted = appearance_id.to_string();
        let appearance = view
            .images
            .iter()
            .find(|image| image.appearance_id == wanted)
            .or_else(|| view.images.first())
            .map_or(wanted.clone(), |image| image.appearance_id.clone());

        let mut largest: Option<Attempt> = None;
        let mut details = Vec::new();
        let mut all_unavailable = true;
        for hotspot in &candidates {
            match self
                .preview(product_type_id, &appearance, &view, &designs, hotspot)
                .await
            {
                Outcome::Done(attempt) => {
                    all_unavailable = false;
                    if largest
                        .as_ref()
                        .is_none_or(|largest| attempt.measurement.visible_pixels > largest.measurement.visible_pixels)
                    {
                        largest = Some(attempt);
                    }
                }
                Outcome::Failed(detail) => {
                    all_unavailable = false;
                    details.push(detail);
                }
                Outcome::Unavailable(detail) => details.push(detail),
            }
        }
        if let Some(largest) = largest {
            let best = self
                .refine_aspect_ratio(product_type_id, &appearance, &view, largest, sized_from_print_area)
                .await;
            return Calibration::Measured {
                hotspot: best.hotspot,
                frame: best.measurement.frame,
                mask: best.measurement.mask,
            };
        }
        let detail = details.join(", ");
        if all_unavailable {
            Calibration::Unavailable(detail)
        } else {
            Calibration::Failed(detail)
        }
    }

    /// Uploads the design pair of one size and answers the view's hotspots that accept it.
    async fn candidates(
        &mut self,
        product_type_id: i64,
        view: &View,
        width: u32,
        height: u32,
    ) -> Outcome<(UploadedDesigns, Vec<String>)> {
        let designs = match self.designs_for(width, height).await {
            Ok(designs) => designs,
            Err(error) => return Outcome::Unavailable(format!("designs/upload: {error}")),
        };
        let available = match self.api.available_hotspots(product_type_id, &designs.a).await {
            Ok(available) => available,
            Err(error) => return Outcome::Unavailable(format!("hotspots: {error}")),
        };
        let candidates = view
            .hotspots
            .iter()
            .map(|hotspot| hotspot.name.clone())
            .filter(|name| available.contains(name))
            .collect();

        Outcome::Done((designs, candidates))
    }
}

fn best_of(winner: Attempt, candidates: [Option<Attempt>; 2]) -> Attempt {
    candidates.into_iter().flatten().fold(winner, |best, candidate| {
        if candidate.measurement.visible_pixels > best.measurement.visible_pixels {
            candidate
        } else {
            best
        }
    })
}

/// The share of the frame's area that is visibly printed, to compare masked all-over fits.
fn visible_fill(measurement: &Measurement) -> f64 {
    let frame_area = (measurement.frame.width as f64 / 100.0) * (measurement.frame.height as f64 / 100.0);
    if frame_area <= 0.0 {
        return 0.0;
    }
    let preview_pixels = f64::from(PREVIEW_EDGE_PIXELS * PREVIEW_EDGE_PIXELS);
    measurement.visible_pixels as f64 / (frame_area / 10_000.0 * preview_pixels)
}

/// The view a design is printed on: the one with a `…_FRONT` hotspot, otherwise the first with any
/// hotspot (a back-only product). Never by view name, because the partner localises names.
fn primary_view(views: &Views) -> Option<&View> {
    views
        .views
        .iter()
        .find(|view| view.hotspots.iter().any(|hotspot| hotspot.name.ends_with("_FRONT")))
        .or_else(|| views.views.iter().find(|view| !view.hotspots.is_empty()))
}

/// The side of the product type's `printAreas` a view's hotspots belong to.
fn view_side_of(view: &View) -> &'static str {
    let names = || view.hotspots.iter().map(|hotspot| hotspot.name.as_str());
    if names().any(|name| name.ends_with("_FRONT") || name.ends_with("_CHEST")) {
        "FRONT"
    } else if names().any(|name| name.ends_with("_BACK") || name == "BACK_COLLAR") {
        "BACK"
    } else if names().any(|name| name == "LEFT") {
        "LEFT"
    } else if names().any(|name| name == "RIGHT") {
        "RIGHT"
    } else {
        "FRONT"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders a design pair the way the partner would: the design scaled into `frame` on a grey
    /// mockup, with everything left of `hidden_left` covered by the garment.
    fn previews(edge: usize, frame: (f64, f64, f64, f64), hidden_left: usize) -> (Vec<u8>, Vec<u8>) {
        let (left, top, width, height) = frame;
        let render = |variant_a: bool| {
            let mut rgba = Vec::with_capacity(edge * edge * 4);
            for y in 0..edge {
                for x in 0..edge {
                    let u = (x as f64 + 0.5 - left) / width;
                    let v = (y as f64 + 0.5 - top) / height;
                    let printed = x >= hidden_left && (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v);
                    let pixel = if printed {
                        let on = |sign: i8| if (sign == 1) == variant_a { 230 } else { 20 };
                        [
                            if variant_a { 20 } else { 230 },
                            on(ruler_sign(u)),
                            on(ruler_sign(v)),
                            255,
                        ]
                    } else {
                        [128, 128, 128, 255]
                    };
                    rgba.extend_from_slice(&pixel);
                }
            }
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, edge as u32, edge as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&rgba).unwrap();
            writer.finish().unwrap();
            bytes
        };
        (render(true), render(false))
    }

    #[test]
    fn the_ruler_alternates_over_thirteen_units() {
        let signs: Vec<i8> = (0..13).map(|unit| ruler_sign((f64::from(unit) + 0.5) / 13.0)).collect();
        assert_eq!(signs, [-1, 1, -1, -1, 1, 1, -1, -1, 1, -1, 1, 1, -1]);
        assert_eq!(transitions().len(), 8);
    }

    #[test]
    fn design_sizes_follow_the_aspect_ratio() {
        assert_eq!(dimensions_for_aspect_ratio(1.0, 4000), (4000, 4000));
        assert_eq!(dimensions_for_aspect_ratio(2.0, 4000), (4000, 2000));
        assert_eq!(dimensions_for_aspect_ratio(1.0 / 3.0, 4000), (1333, 4000));
        assert_eq!(dimensions_for_aspect_ratio(100.0, 4000), (4000, 667));
    }

    #[test]
    fn a_design_pair_is_complementary() {
        let (a, b) = design_pngs(26, 13);
        let (width, height, a) = rgba_of(&a).unwrap();
        let (_, _, b) = rgba_of(&b).unwrap();
        assert_eq!((width, height), (26, 13));
        assert!(
            a.chunks(4)
                .zip(b.chunks(4))
                .all(|(a, b)| (0..3).all(|c| a[c] == 255 - b[c]))
        );
    }

    #[test]
    fn a_frame_inside_the_picture_is_measured_without_a_mask() {
        let (a, b) = previews(400, (100.0, 80.0, 260.0, 195.0), 0);

        let measurement = measure_print_frame(&a, &b, 260.0 / 195.0).unwrap();

        assert_eq!(
            measurement.frame,
            FrameHundredths {
                left: 2500,
                top: 2000,
                width: 6500,
                height: 4875
            }
        );
        assert_eq!(measurement.mask, None);
    }

    #[test]
    fn a_partly_hidden_frame_gets_a_mask() {
        let (a, b) = previews(400, (100.0, 80.0, 260.0, 195.0), 200);

        let measurement = measure_print_frame(&a, &b, 260.0 / 195.0).unwrap();

        assert_eq!(
            measurement.frame,
            FrameHundredths {
                left: 2500,
                top: 2000,
                width: 6500,
                height: 4875
            }
        );
        assert!(measurement.mask.unwrap().starts_with("data:image/png;base64,"));
    }

    #[test]
    fn identical_previews_show_no_print_area() {
        let (a, _) = previews(100, (10.0, 10.0, 50.0, 50.0), 0);

        assert_eq!(
            measure_print_frame(&a, &a, 1.0).unwrap_err(),
            MeasurementFailure::NoPrintArea
        );
        assert_eq!(
            measure_print_frame(b"no png", &a, 1.0).unwrap_err(),
            MeasurementFailure::UnreadableImage
        );
    }
}
