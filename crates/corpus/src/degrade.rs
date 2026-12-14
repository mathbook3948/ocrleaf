use crate::geometry;
use crate::image::GrayImage;
use crate::prng::SplitMix64;
use crate::truth::Truth;

const SOURCE_DPI: u32 = 300;

/// A page image together with its ground truth in the image's own pixel coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub image: GrayImage,
    pub truth: Truth,
}

/// One deterministic damage to a page. Each moves the truth boxes with the pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Degradation {
    /// Turns the page clockwise on an expanded white canvas, bilinear except for multiples of 90.
    Rotate { degrees: f32 },
    /// Resamples a 300 dpi page to the given dpi by area averaging.
    Downscale { dpi: u32 },
    /// Three box blur passes of the given radius, close to a Gaussian.
    Blur { radius: usize },
    /// Adds noise of at most the given amplitude to every pixel.
    Noise { amplitude: u32 },
    /// Scales the distance from mid gray by a percentage, then shifts the level.
    Contrast { percent: i32, shift: i32 },
    /// Darkens the page toward its bottom right corner by up to the given level out of 255.
    Lighting { strength: u8 },
}

impl Degradation {
    /// Applies the damage. The seed drives the noise and nothing else.
    pub fn apply(self, page: &Page, seed: u64) -> Page {
        match self {
            Degradation::Rotate { degrees } => geometry::rotate(page, degrees),
            Degradation::Downscale { dpi } => geometry::downscale(page, dpi, SOURCE_DPI),
            Degradation::Blur { radius } => with_image(page, blur(&page.image, radius)),
            Degradation::Noise { amplitude } => {
                with_image(page, noise(&page.image, amplitude, seed))
            }
            Degradation::Contrast { percent, shift } => {
                with_image(page, contrast(&page.image, percent, shift))
            }
            Degradation::Lighting { strength } => with_image(page, lighting(&page.image, strength)),
        }
    }
}

fn with_image(page: &Page, image: GrayImage) -> Page {
    Page {
        image,
        truth: page.truth.clone(),
    }
}

fn box_blur_rows(pixels: &mut [u8], width: usize, radius: usize) {
    let window = 2 * radius + 1;
    let last = width - 1;
    let mut source = vec![0u8; width];
    for row in pixels.chunks_exact_mut(width) {
        source.copy_from_slice(row);
        let mut sum: usize = (0..window)
            .map(|offset| usize::from(source[offset.saturating_sub(radius).min(last)]))
            .sum();
        for x in 0..width {
            row[x] = ((sum + window / 2) / window) as u8;
            let entering = usize::from(source[(x + radius + 1).min(last)]);
            let leaving = usize::from(source[x.saturating_sub(radius)]);
            sum = sum + entering - leaving;
        }
    }
}

fn transpose(pixels: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = vec![0u8; pixels.len()];
    for y in 0..height {
        for x in 0..width {
            out[x * height + y] = pixels[y * width + x];
        }
    }
    out
}

fn blur(image: &GrayImage, radius: usize) -> GrayImage {
    if radius == 0 {
        return image.clone();
    }
    let (width, height) = (image.width, image.height);
    let mut pixels = image.pixels.clone();
    for _ in 0..3 {
        box_blur_rows(&mut pixels, width, radius);
    }
    let mut columns = transpose(&pixels, width, height);
    for _ in 0..3 {
        box_blur_rows(&mut columns, height, radius);
    }
    GrayImage {
        width,
        height,
        pixels: transpose(&columns, height, width),
    }
}

fn clamp_level(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

fn noise(image: &GrayImage, amplitude: u32, seed: u64) -> GrayImage {
    let mut rng = SplitMix64::new(seed);
    let span = 2 * amplitude + 1;
    let mut out = image.clone();
    for pixel in &mut out.pixels {
        let sum = rng.below(span) as i32 + rng.below(span) as i32 - 2 * amplitude as i32;
        *pixel = clamp_level(i32::from(*pixel) + sum / 2);
    }
    out
}

fn contrast(image: &GrayImage, percent: i32, shift: i32) -> GrayImage {
    let mut out = image.clone();
    for pixel in &mut out.pixels {
        *pixel = clamp_level((i32::from(*pixel) - 128) * percent / 100 + 128 + shift);
    }
    out
}

fn lighting(image: &GrayImage, strength: u8) -> GrayImage {
    let (width, height) = (image.width, image.height);
    let mut out = image.clone();
    for y in 0..height {
        let down = (y * 1000 / height) as u32;
        for x in 0..width {
            let across = (x * 1000 / width) as u32;
            let darkness = u32::from(strength) * (2 * across + down) / 3000;
            let keep = 255 - darkness;
            let level = u32::from(image.get(x, y)) * keep / 255;
            out.set(x, y, level as u8);
        }
    }
    out
}

#[cfg(test)]
#[path = "degrade.test.rs"]
mod tests;
