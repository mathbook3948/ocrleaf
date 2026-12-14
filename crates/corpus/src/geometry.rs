use std::f32::consts::PI;

use crate::degrade::Page;
use crate::image::GrayImage;
use crate::rect::Rect;
use crate::truth::Truth;

const WHITE: u8 = 255;

/// The sine and cosine of an angle, from a fixed series in single precision, so that the result
/// is the same on every platform.
pub fn sin_cos(radians: f32) -> (f32, f32) {
    let square = radians * radians;
    let mut sin = radians;
    let mut sin_term = radians;
    let mut cos = 1.0;
    let mut cos_term = 1.0;
    for n in 1..=8 {
        let n = n as f32;
        cos_term *= -square / ((2.0 * n - 1.0) * (2.0 * n));
        cos += cos_term;
        sin_term *= -square / ((2.0 * n) * (2.0 * n + 1.0));
        sin += sin_term;
    }
    (sin, cos)
}

fn map_truth(truth: &Truth, width: usize, height: usize, map: impl Fn(Rect) -> Rect) -> Truth {
    let mut mapped = truth.clone();
    for line in &mut mapped.lines {
        line.rect = map(line.rect).clamped(width as f32, height as f32);
    }
    for glyph in &mut mapped.chars {
        glyph.rect = map(glyph.rect).clamped(width as f32, height as f32);
    }
    mapped
}

fn quarter_turn(page: &Page) -> Page {
    let (width, height) = (page.image.width, page.image.height);
    let mut image = GrayImage::filled(height, width, WHITE);
    for y in 0..height {
        for x in 0..width {
            image.set(height - 1 - y, x, page.image.get(x, y));
        }
    }
    let source_height = height as f32;
    let truth = map_truth(&page.truth, height, width, |rect| {
        Rect::new(
            source_height - rect.y1,
            rect.x0,
            source_height - rect.y0,
            rect.x1,
        )
    });
    Page { image, truth }
}

fn sample(image: &GrayImage, x: i64, y: i64) -> f32 {
    if x < 0 || y < 0 || x >= image.width as i64 || y >= image.height as i64 {
        f32::from(WHITE)
    } else {
        f32::from(image.get(x as usize, y as usize))
    }
}

fn small_rotation(page: &Page, degrees: f32) -> Page {
    let (sin, cos) = sin_cos(degrees * PI / 180.0);
    let (width, height) = (page.image.width as f32, page.image.height as f32);
    let new_width = ((width * cos.abs() + height * sin.abs()).ceil() as usize).max(1);
    let new_height = ((width * sin.abs() + height * cos.abs()).ceil() as usize).max(1);
    let (cx, cy) = (width / 2.0, height / 2.0);
    let (ncx, ncy) = (new_width as f32 / 2.0, new_height as f32 / 2.0);
    let mut image = GrayImage::filled(new_width, new_height, WHITE);
    for y in 0..new_height {
        let dy = y as f32 + 0.5 - ncy;
        for x in 0..new_width {
            let dx = x as f32 + 0.5 - ncx;
            let fx = cos * dx + sin * dy + cx - 0.5;
            let fy = -sin * dx + cos * dy + cy - 0.5;
            let (floor_x, floor_y) = (fx.floor(), fy.floor());
            let (tx, ty) = (fx - floor_x, fy - floor_y);
            let (ix, iy) = (floor_x as i64, floor_y as i64);
            let top =
                sample(&page.image, ix, iy) * (1.0 - tx) + sample(&page.image, ix + 1, iy) * tx;
            let bottom = sample(&page.image, ix, iy + 1) * (1.0 - tx)
                + sample(&page.image, ix + 1, iy + 1) * tx;
            let value = top * (1.0 - ty) + bottom * ty;
            image.set(x, y, (value + 0.5) as u8);
        }
    }
    let truth = map_truth(&page.truth, new_width, new_height, |rect| {
        let moved: Vec<(f32, f32)> = rect
            .corners()
            .iter()
            .map(|&(x, y)| {
                (
                    cos * (x - cx) - sin * (y - cy) + ncx,
                    sin * (x - cx) + cos * (y - cy) + ncy,
                )
            })
            .collect();
        Rect::bounding(&moved).unwrap_or(rect)
    });
    Page { image, truth }
}

pub(crate) fn rotate(page: &Page, degrees: f32) -> Page {
    let normal = (degrees + 180.0).rem_euclid(360.0) - 180.0;
    let quarters = (normal / 90.0).round();
    let remainder = normal - quarters * 90.0;
    let mut turned = page.clone();
    for _ in 0..(quarters as i32).rem_euclid(4) {
        turned = quarter_turn(&turned);
    }
    if remainder == 0.0 {
        turned
    } else {
        small_rotation(&turned, remainder)
    }
}

fn overlap(start: usize, end: usize, from: usize, to: usize) -> u64 {
    end.min(to).saturating_sub(start.max(from)) as u64
}

pub(crate) fn downscale(page: &Page, dpi: u32, source_dpi: u32) -> Page {
    let (width, height) = (page.image.width, page.image.height);
    let scaled = |size: usize| {
        ((size as u64 * u64::from(dpi) + u64::from(source_dpi) / 2) / u64::from(source_dpi)).max(1)
            as usize
    };
    let (new_width, new_height) = (scaled(width), scaled(height));

    let mut across = vec![0u64; new_width * height];
    for y in 0..height {
        for x in 0..new_width {
            let (from, to) = (x * width, (x + 1) * width);
            let first = from / new_width;
            let last = (to - 1) / new_width;
            let mut sum = 0u64;
            for source in first..=last.min(width - 1) {
                let weight = overlap(source * new_width, (source + 1) * new_width, from, to);
                sum += weight * u64::from(page.image.get(source, y));
            }
            across[y * new_width + x] = sum;
        }
    }
    let mut image = GrayImage::filled(new_width, new_height, WHITE);
    let area = (width * height) as u64;
    for y in 0..new_height {
        let (from, to) = (y * height, (y + 1) * height);
        let first = from / new_height;
        let last = ((to - 1) / new_height).min(height - 1);
        for x in 0..new_width {
            let mut sum = 0u64;
            for source in first..=last {
                let weight = overlap(source * new_height, (source + 1) * new_height, from, to);
                sum += weight * across[source * new_width + x];
            }
            image.set(x, y, ((sum + area / 2) / area) as u8);
        }
    }
    let (scale_x, scale_y) = (
        new_width as f32 / width as f32,
        new_height as f32 / height as f32,
    );
    let truth = map_truth(&page.truth, new_width, new_height, |rect| {
        Rect::new(
            rect.x0 * scale_x,
            rect.y0 * scale_y,
            rect.x1 * scale_x,
            rect.y1 * scale_y,
        )
    });
    Page { image, truth }
}

#[cfg(test)]
#[path = "geometry.test.rs"]
mod tests;
