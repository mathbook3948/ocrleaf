use crate::work;

/// The side of the normalized glyph image.
pub const SIDE: usize = 32;
/// The side of the box that the longer side of a glyph is fitted to, leaving a margin of one pixel.
pub const FIT: usize = 30;
/// The number of sampling points along one side of a direction plane.
pub const GRID: usize = 8;
/// The number of gradient directions.
pub const DIRECTIONS: usize = 8;
/// The length of the feature vector.
pub const FEATURE_DIM: usize = DIRECTIONS * GRID * GRID;
/// The Euclidean length of a feature vector after normalization, in integer units.
pub const FEATURE_NORM: u64 = 16384;
/// The most pixels along one side of the glyph raster that features are taken from.
pub const RASTER_SIDE: usize = 128;

const AREA: usize = SIDE * SIDE;
const TAPS: usize = 16;
const KERNEL: [i64; 8] = [985, 724, 390, 155, 45, 10, 2, 0];
const AXIS_LENGTH: i64 = 1024;
const DIAGONAL_LENGTH: i64 = 1448;
const LENGTH_SHIFT: u32 = 4;
const DIRECTION_VECTORS: [(i32, i32); DIRECTIONS] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// The feature vector of one glyph, a unit-length vector in integer units.
pub type Feature = [i16; FEATURE_DIM];

/// The work areas that feature extraction needs, allocated once and reused for every glyph.
#[derive(Debug)]
pub struct Scratch {
    fitted: [u32; RASTER_SIDE * FIT],
    gray: [u16; AREA],
    smooth: [u16; AREA],
    planes: [[i32; AREA]; DIRECTIONS],
    across: [[i32; SIDE * GRID]; DIRECTIONS],
}

impl Scratch {
    /// Work areas that hold nothing yet.
    pub fn new() -> Self {
        Self {
            fitted: [0; RASTER_SIDE * FIT],
            gray: [0; AREA],
            smooth: [0; AREA],
            planes: [[0; AREA]; DIRECTIONS],
            across: [[0; SIDE * GRID]; DIRECTIONS],
        }
    }
}

impl Default for Scratch {
    fn default() -> Self {
        Self::new()
    }
}

/// The integer square root, rounded down.
pub fn isqrt(value: u64) -> u64 {
    if value < 2 {
        return value;
    }
    let mut remainder = value;
    let mut result = 0u64;
    let mut bit = 1u64 << ((63 - value.leading_zeros()) & !1);
    while bit != 0 {
        if remainder >= result + bit {
            remainder -= result + bit;
            result = (result >> 1) + bit;
        } else {
            result >>= 1;
        }
        bit >>= 2;
    }
    result
}

fn overlap(source: usize, target: usize, source_size: usize, target_size: usize) -> u32 {
    let (start, end) = (source * target_size, (source + 1) * target_size);
    let (from, to) = (target * source_size, (target + 1) * source_size);
    end.min(to).saturating_sub(start.max(from)) as u32
}

fn fit_to_square(raster: &[u8], width: usize, height: usize, scratch: &mut Scratch) {
    let longer = width.max(height);
    let fitted = |side: usize| ((side * FIT * 2 + longer) / (2 * longer)).clamp(1, FIT);
    let (fit_width, fit_height) = (fitted(width), fitted(height));
    for y in 0..height {
        for x in 0..fit_width {
            let first = x * width / fit_width;
            let last = (((x + 1) * width - 1) / fit_width).min(width - 1);
            let mut sum = 0u32;
            for source in first..=last {
                if raster[y * width + source] != 0 {
                    sum += overlap(source, x, width, fit_width);
                }
            }
            scratch.fitted[y * FIT + x] = sum;
        }
        work::add(fit_width as u64);
    }
    let (left, top) = ((SIDE - fit_width) / 2, (SIDE - fit_height) / 2);
    let total = (width * height) as u64;
    scratch.gray.fill(0);
    for y in 0..fit_height {
        let first = y * height / fit_height;
        let last = (((y + 1) * height - 1) / fit_height).min(height - 1);
        for x in 0..fit_width {
            let mut sum = 0u64;
            for source in first..=last {
                sum += u64::from(overlap(source, y, height, fit_height))
                    * u64::from(scratch.fitted[source * FIT + x]);
            }
            let level = (sum * 255 + total / 2) / total;
            scratch.gray[(top + y) * SIDE + left + x] = level.min(255) as u16;
        }
        work::add(fit_width as u64);
    }
}

fn smooth(scratch: &mut Scratch) {
    let (gray, smooth) = (&scratch.gray, &mut scratch.smooth);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let at = |dx: isize, dy: isize| -> u32 {
                let (px, py) = (x as isize + dx, y as isize + dy);
                if px < 0 || py < 0 || px >= SIDE as isize || py >= SIDE as isize {
                    0
                } else {
                    u32::from(gray[py as usize * SIDE + px as usize])
                }
            };
            let sum = at(-1, -1)
                + 2 * at(0, -1)
                + at(1, -1)
                + 2 * at(-1, 0)
                + 4 * at(0, 0)
                + 2 * at(1, 0)
                + at(-1, 1)
                + 2 * at(0, 1)
                + at(1, 1);
            smooth[y * SIDE + x] = ((sum + 8) / 16) as u16;
        }
    }
    work::add(AREA as u64);
}

fn decompose_gradients(scratch: &mut Scratch) {
    for plane in &mut scratch.planes {
        plane.fill(0);
    }
    let smooth = &scratch.smooth;
    let at = |x: isize, y: isize| -> i32 {
        if x < 0 || y < 0 || x >= SIDE as isize || y >= SIDE as isize {
            0
        } else {
            i32::from(smooth[y as usize * SIDE + x as usize])
        }
    };
    for y in 0..SIDE as isize {
        for x in 0..SIDE as isize {
            let gx = at(x + 1, y - 1) + 2 * at(x + 1, y) + at(x + 1, y + 1)
                - at(x - 1, y - 1)
                - 2 * at(x - 1, y)
                - at(x - 1, y + 1);
            let gy = at(x - 1, y + 1) + 2 * at(x, y + 1) + at(x + 1, y + 1)
                - at(x - 1, y - 1)
                - 2 * at(x, y - 1)
                - at(x + 1, y - 1);
            if gx == 0 && gy == 0 {
                continue;
            }
            for k in 0..DIRECTIONS {
                let next = (k + 1) % DIRECTIONS;
                let (ux, uy) = DIRECTION_VECTORS[k];
                let (vx, vy) = DIRECTION_VECTORS[next];
                let first = gx * vy - gy * vx;
                let second = ux * gy - uy * gx;
                if first >= 0 && second >= 0 {
                    let length = |direction: usize| {
                        if direction.is_multiple_of(2) {
                            AXIS_LENGTH
                        } else {
                            DIAGONAL_LENGTH
                        }
                    };
                    let index = y as usize * SIDE + x as usize;
                    scratch.planes[k][index] =
                        ((i64::from(first) * length(k)) >> LENGTH_SHIFT) as i32;
                    scratch.planes[next][index] =
                        ((i64::from(second) * length(next)) >> LENGTH_SHIFT) as i32;
                    break;
                }
            }
        }
    }
    work::add(AREA as u64);
}

fn tap_weight(pixel: isize, sample: usize) -> i64 {
    let doubled = (2 * pixel - (8 * sample as isize + 3)).unsigned_abs();
    KERNEL[(doubled - 1) / 2 % 8]
}

fn sample_planes(scratch: &mut Scratch, out: &mut Feature) {
    for k in 0..DIRECTIONS {
        for y in 0..SIDE {
            for sample in 0..GRID {
                let first = 4 * sample as isize - 6;
                let mut sum = 0i64;
                for pixel in first..first + TAPS as isize {
                    if (0..SIDE as isize).contains(&pixel) {
                        sum += tap_weight(pixel, sample)
                            * i64::from(scratch.planes[k][y * SIDE + pixel as usize]);
                    }
                }
                scratch.across[k][y * GRID + sample] = sum as i32;
            }
        }
    }
    let mut roots = [0u64; FEATURE_DIM];
    let mut energy = 0u64;
    for k in 0..DIRECTIONS {
        for row in 0..GRID {
            let first = 4 * row as isize - 6;
            for sample in 0..GRID {
                let mut sum = 0i64;
                for pixel in first..first + TAPS as isize {
                    if (0..SIDE as isize).contains(&pixel) {
                        sum += tap_weight(pixel, row)
                            * i64::from(scratch.across[k][pixel as usize * GRID + sample]);
                    }
                }
                let root = isqrt(sum.max(0) as u64);
                roots[(k * GRID + row) * GRID + sample] = root;
                energy += root * root;
            }
        }
    }
    work::add(FEATURE_DIM as u64);
    let norm = isqrt(energy).max(1);
    for (slot, &root) in out.iter_mut().zip(roots.iter()) {
        *slot = ((root * FEATURE_NORM + norm / 2) / norm).min(i16::MAX as u64) as i16;
    }
}

/// Extracts the feature vector of a glyph from a tight raster of ink, where a nonzero byte is ink.
///
/// The raster is fitted into the normalized image keeping its aspect ratio, smoothed, turned into
/// eight direction planes by soft assignment of the gradient to the two nearest directions,
/// sampled with a Gaussian at an 8 by 8 grid, square-rooted, and normalized to unit length. Every
/// step is integer arithmetic, so the same raster gives the same bits on every platform.
pub fn extract(
    raster: &[u8],
    width: usize,
    height: usize,
    scratch: &mut Scratch,
    out: &mut Feature,
) {
    out.fill(0);
    if width == 0 || height == 0 || width > RASTER_SIDE || height > RASTER_SIDE {
        return;
    }
    fit_to_square(raster, width, height, scratch);
    smooth(scratch);
    decompose_gradients(scratch);
    sample_planes(scratch, out);
}

#[cfg(test)]
#[path = "features.test.rs"]
mod tests;
