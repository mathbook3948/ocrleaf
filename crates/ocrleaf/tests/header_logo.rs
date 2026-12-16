mod common;

use common::Label;
use common::Placed;
use common::line_label;
use common::report;
use corpus::GrayImage;
use corpus::Rect;
use ocrleaf::Options;
use ocrleaf::read_gray;

const WIDTH: usize = 2400;
const HEIGHT: usize = 300;

fn fill(image: &mut GrayImage, rect: (usize, usize, usize, usize)) {
    for y in rect.1..rect.3 {
        for x in rect.0..rect.2 {
            image.set(x, y, 0);
        }
    }
}

fn ring(image: &mut GrayImage, center: (usize, usize), inner: f32, outer: f32) {
    let reach = outer as usize + 1;
    for y in center.1 - reach..center.1 + reach {
        for x in center.0 - reach..center.0 + reach {
            let distance = (((x as f32 - center.0 as f32).powi(2)
                + (y as f32 - center.1 as f32).powi(2))
            .sqrt())
            .abs();
            if distance >= inner && distance <= outer {
                image.set(x, y, 0);
            }
        }
    }
}

fn shield(image: &mut GrayImage, corner: (usize, usize)) {
    for row in 0..2 {
        for column in 0..2 {
            let left = corner.0 + column * 125;
            let top = corner.1 + row * 125;
            fill(image, (left, top, left + 105, top + 105));
        }
    }
}

fn logotype(image: &mut GrayImage, corner: (usize, usize)) {
    fill(image, (corner.0, corner.1, corner.0 + 40, corner.1 + 120));
    ring(image, (corner.0 + 130, corner.1 + 60), 28.0, 62.0);
    fill(
        image,
        (corner.0 + 220, corner.1, corner.0 + 260, corner.1 + 120),
    );
}

struct Header {
    image: GrayImage,
    placed: Vec<Placed>,
}

fn header() -> Header {
    let mut image = GrayImage::filled(WIDTH, HEIGHT, 255);
    shield(&mut image, (60, 20));
    logotype(&mut image, (1500, 20));
    let mut placed = Vec::new();
    let mut put = |label: Label, corner: (usize, usize)| {
        for y in 0..label.crop.height {
            for x in 0..label.crop.width {
                image.set(corner.0 + x, corner.1 + y, label.crop.get(x, y));
            }
        }
        placed.push(Placed {
            rect: Rect::new(
                corner.0 as f32,
                corner.1 as f32,
                (corner.0 + label.crop.width) as f32,
                (corner.1 + label.crop.height) as f32,
            ),
            text: label.text,
        });
    };
    put(
        line_label("en-memo", "Site leads, Inventory, Dispatch"),
        (340, 40),
    );
    put(line_label("en-memo", "Tuesday, 9 June 2026"), (340, 100));
    put(
        line_label("en-memo", "Moving racks B7-B19 on 22-24 June"),
        (340, 190),
    );
    put(line_label("en-memo", "Date:"), (1800, 25));
    put(line_label("en-memo", "From:"), (1800, 75));
    Header { image, placed }
}

fn enlarged(image: &GrayImage, factor: usize) -> GrayImage {
    let mut out = GrayImage::filled(image.width * factor, image.height * factor, 255);
    let sample = |x: f32, y: f32| {
        let (x, y) = (
            x.clamp(0.0, (image.width - 1) as f32),
            y.clamp(0.0, (image.height - 1) as f32),
        );
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = (
            (x0 + 1).min(image.width - 1),
            (y0 + 1).min(image.height - 1),
        );
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let top = f32::from(image.get(x0, y0)) * (1.0 - fx) + f32::from(image.get(x1, y0)) * fx;
        let bottom = f32::from(image.get(x0, y1)) * (1.0 - fx) + f32::from(image.get(x1, y1)) * fx;
        (top * (1.0 - fy) + bottom * fy).round() as u8
    };
    for y in 0..out.height {
        for x in 0..out.width {
            let at = |v: usize| (v as f32 + 0.5) / factor as f32 - 0.5;
            out.set(x, y, sample(at(x), at(y)));
        }
    }
    out
}

fn scaled(placed: &[Placed], factor: f32) -> Vec<Placed> {
    placed
        .iter()
        .map(|p| Placed {
            rect: Rect::new(
                p.rect.x0 * factor,
                p.rect.y0 * factor,
                p.rect.x1 * factor,
                p.rect.y1 * factor,
            ),
            text: p.text.clone(),
        })
        .collect()
}

fn read_at(image: &GrayImage, dpi: u32, expected: &[Placed]) -> (Vec<String>, Vec<String>) {
    let text = read_gray(
        image.width,
        image.height,
        Some(dpi),
        &image.pixels,
        &Options::default(),
    )
    .unwrap();
    let found = report(&text, expected);
    (found.lost, found.misread)
}

fn assert_read(dpi: u32, factor: usize, keep: usize) {
    let source = header();
    let big = if factor == 1 {
        source.image.clone()
    } else {
        enlarged(&source.image, factor)
    };
    let rows = big.height * keep / HEIGHT;
    let mut cut = GrayImage::filled(big.width, rows, 255);
    cut.pixels.copy_from_slice(&big.pixels[..big.width * rows]);
    let expected: Vec<Placed> = scaled(&source.placed, factor as f32)
        .into_iter()
        .filter(|p| p.rect.y1 <= rows as f32)
        .collect();
    assert!(!expected.is_empty());
    let (lost, misread) = read_at(&cut, dpi, &expected);
    assert!(lost.is_empty(), "lost {lost:?}");
    assert!(misread.is_empty(), "misread {misread:?}");
}

#[test]
fn a_header_with_art_reads_its_text_at_300_dpi() {
    assert_read(300, 1, HEIGHT);
}

#[test]
fn a_header_with_art_reads_its_text_at_600_dpi() {
    assert_read(600, 2, HEIGHT);
}

#[test]
fn a_header_with_art_reads_its_text_at_450_dpi() {
    let source = header();
    let big = enlarged(&source.image, 3);
    let (lost, misread) = read_at(&big, 900, &scaled(&source.placed, 3.0));
    assert!(lost.is_empty(), "lost {lost:?}");
    assert!(misread.is_empty(), "misread {misread:?}");
}

#[test]
fn a_short_strip_of_a_header_reads_at_300_dpi() {
    assert_read(300, 1, 120);
}

#[test]
fn a_short_strip_of_a_header_reads_at_600_dpi() {
    assert_read(600, 2, 120);
}

#[test]
fn a_tall_strip_of_a_header_reads_at_300_dpi() {
    assert_read(300, 1, 180);
}

#[test]
fn a_tall_strip_of_a_header_reads_at_600_dpi() {
    assert_read(600, 2, 180);
}
