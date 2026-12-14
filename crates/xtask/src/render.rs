use ab_glyph::Font;
use ab_glyph::FontVec;
use ab_glyph::PxScale;
use ab_glyph::VariableFont;
use ab_glyph::point;
use corpus::SplitMix64;
use ocrleaf::build::RASTER_SIDE;

pub const SIZES: [f32; 3] = [24.0, 32.0, 48.0];
pub const VARIANTS_PER_SIZE: usize = 4;
const MAX_ANGLE_TENTHS: u32 = 15;
const THRESHOLDS: [f32; 3] = [0.35, 0.5, 0.65];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Variant {
    pub degrees: f64,
    pub blur: bool,
    pub threshold: f32,
    pub morph: i8,
}

impl Variant {
    pub const PLAIN: Variant = Variant {
        degrees: 0.0,
        blur: false,
        threshold: 0.5,
        morph: 0,
    };

    pub fn random(rng: &mut SplitMix64) -> Variant {
        let tenths = rng.below(2 * MAX_ANGLE_TENTHS + 1) as i32 - MAX_ANGLE_TENTHS as i32;
        let morph = match rng.below(4) {
            0 => -1,
            1 => 1,
            _ => 0,
        };
        Variant {
            degrees: f64::from(tenths) / 10.0,
            blur: rng.below(2) == 1,
            threshold: THRESHOLDS[rng.below(3) as usize],
            morph,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub height: f32,
    pub offset: f32,
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    pub width: usize,
    pub height: usize,
    pub ink: Vec<u8>,
    pub shape: Shape,
}

pub fn instance(bytes: &[u8], weight: Option<u16>) -> Result<FontVec, String> {
    let mut font = FontVec::try_from_vec(bytes.to_vec()).map_err(|error| error.to_string())?;
    if let Some(weight) = weight {
        font.set_variation(b"wght", f32::from(weight));
    }
    Ok(font)
}

pub fn has_glyph(font: &FontVec, c: char) -> bool {
    font.glyph_id(c).0 != 0
}

fn coverage(font: &FontVec, c: char, em: f32) -> Option<(Vec<f32>, usize, Shape)> {
    let units = font.units_per_em().unwrap_or(1000.0);
    let scale = PxScale::from(em * font.height_unscaled() / units);
    let side = (em * 2.6).ceil() as usize;
    let (pen_x, baseline) = (em * 0.8, em * 1.6);
    let glyph = font
        .glyph_id(c)
        .with_scale_and_position(scale, point(pen_x, baseline));
    let outline = font.outline_glyph(glyph)?;
    let bounds = outline.px_bounds();
    let mut canvas = vec![0f32; side * side];
    outline.draw(|x, y, value| {
        let (x, y) = (
            bounds.min.x as i64 + i64::from(x),
            bounds.min.y as i64 + i64::from(y),
        );
        if x >= 0 && y >= 0 && (x as usize) < side && (y as usize) < side {
            canvas[y as usize * side + x as usize] = value;
        }
    });
    let shape = Shape {
        height: (bounds.max.y - bounds.min.y) / em,
        offset: (baseline - (bounds.min.y + bounds.max.y) / 2.0) / em,
        width: (bounds.max.x - bounds.min.x) / em,
    };
    Some((canvas, side, shape))
}

fn rotate(canvas: &[f32], side: usize, degrees: f64) -> Vec<f32> {
    if degrees == 0.0 {
        return canvas.to_vec();
    }
    let (sin, cos) = corpus::sin_cos(degrees.to_radians() as f32);
    let (sin, cos) = (f64::from(sin), f64::from(cos));
    let center = side as f64 / 2.0;
    let mut out = vec![0f32; side * side];
    let at = |x: i64, y: i64| -> f32 {
        if x < 0 || y < 0 || x >= side as i64 || y >= side as i64 {
            0.0
        } else {
            canvas[y as usize * side + x as usize]
        }
    };
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = (x as f64 + 0.5 - center, y as f64 + 0.5 - center);
            let fx = cos * dx + sin * dy + center - 0.5;
            let fy = -sin * dx + cos * dy + center - 0.5;
            let (ix, iy) = (fx.floor(), fy.floor());
            let (tx, ty) = ((fx - ix) as f32, (fy - iy) as f32);
            let (ix, iy) = (ix as i64, iy as i64);
            let top = at(ix, iy) * (1.0 - tx) + at(ix + 1, iy) * tx;
            let bottom = at(ix, iy + 1) * (1.0 - tx) + at(ix + 1, iy + 1) * tx;
            out[y * side + x] = top * (1.0 - ty) + bottom * ty;
        }
    }
    out
}

fn blur(canvas: &[f32], side: usize) -> Vec<f32> {
    let mut across = vec![0f32; side * side];
    for y in 0..side {
        for x in 0..side {
            let left = if x > 0 { canvas[y * side + x - 1] } else { 0.0 };
            let right = if x + 1 < side {
                canvas[y * side + x + 1]
            } else {
                0.0
            };
            across[y * side + x] = (left + 2.0 * canvas[y * side + x] + right) / 4.0;
        }
    }
    let mut out = vec![0f32; side * side];
    for y in 0..side {
        for x in 0..side {
            let up = if y > 0 {
                across[(y - 1) * side + x]
            } else {
                0.0
            };
            let down = if y + 1 < side {
                across[(y + 1) * side + x]
            } else {
                0.0
            };
            out[y * side + x] = (up + 2.0 * across[y * side + x] + down) / 4.0;
        }
    }
    out
}

fn morph(ink: &[u8], side: usize, direction: i8) -> Vec<u8> {
    let mut out = vec![0u8; side * side];
    for y in 0..side {
        for x in 0..side {
            let at = |dx: isize, dy: isize| -> u8 {
                let (px, py) = (x as isize + dx, y as isize + dy);
                if px < 0 || py < 0 || px >= side as isize || py >= side as isize {
                    0
                } else {
                    ink[py as usize * side + px as usize]
                }
            };
            let neighbors = [at(-1, 0), at(1, 0), at(0, -1), at(0, 1)];
            let here = ink[y * side + x];
            out[y * side + x] = if direction > 0 {
                u8::from(here != 0 || neighbors.iter().any(|&n| n != 0))
            } else {
                u8::from(here != 0 && neighbors.iter().all(|&n| n != 0))
            };
        }
    }
    out
}

fn crop(ink: &[u8], side: usize) -> Option<(Vec<u8>, usize, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (side, side, 0, 0);
    for y in 0..side {
        for x in 0..side {
            if ink[y * side + x] != 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 == 0 || x1 - x0 > RASTER_SIDE || y1 - y0 > RASTER_SIDE {
        return None;
    }
    let (width, height) = (x1 - x0, y1 - y0);
    let mut out = Vec::with_capacity(width * height);
    for y in y0..y1 {
        out.extend_from_slice(&ink[y * side + x0..y * side + x1]);
    }
    Some((out, width, height))
}

pub fn render(font: &FontVec, c: char, em: f32, variant: &Variant) -> Option<Rendered> {
    let (canvas, side, shape) = coverage(font, c, em)?;
    let mut canvas = rotate(&canvas, side, variant.degrees);
    if variant.blur {
        canvas = blur(&canvas, side);
    }
    let mut ink: Vec<u8> = canvas
        .iter()
        .map(|&value| u8::from(value >= variant.threshold))
        .collect();
    if variant.morph != 0 {
        ink = morph(&ink, side, variant.morph);
    }
    let (ink, width, height) = crop(&ink, side)?;
    Some(Rendered {
        width,
        height,
        ink,
        shape,
    })
}

#[cfg(test)]
#[path = "render.test.rs"]
mod tests;
