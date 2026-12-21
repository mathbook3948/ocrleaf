use crate::error::StageError;
use crate::work;

/// The resolution the stages are tuned for, and the most they work at.
pub(crate) const TARGET_DPI: u32 = 300;
/// The least resolution the stages work at, since smaller glyphs binarize badly.
pub(crate) const MIN_DPI: u32 = 200;
/// The most pixels a normalized page may have.
pub(crate) const MAX_PIXELS: u64 = 40_000_000;
/// The most pixels along one side of a normalized page.
pub(crate) const MAX_SIDE: usize = 65_535;

/// The declared shape of a page whose rows are handed over one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageSpec {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) dpi: u32,
}

/// How the input page maps to the normalized page the stages see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scale {
    pub(crate) input_width: usize,
    pub(crate) input_height: usize,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) dpi: u32,
}

impl Scale {
    /// Maps a point in normalized edge coordinates back to input edge coordinates.
    pub(crate) fn to_input(self, x: f32, y: f32) -> (f32, f32) {
        (
            x * self.input_width as f32 / self.width as f32,
            y * self.input_height as f32 / self.height as f32,
        )
    }

    /// A length given in pixels at 300 dpi, in pixels of the normalized page, at least one.
    pub(crate) fn pixels(&self, at_target: u32) -> u32 {
        ((u64::from(at_target) * u64::from(self.dpi) + 150) / 300).max(1) as u32
    }
}

fn overlap(start: usize, end: usize, from: usize, to: usize) -> u64 {
    end.min(to).saturating_sub(start.max(from)) as u64
}

#[derive(Debug)]
struct Down {
    across: Vec<u64>,
    current: Vec<u64>,
    next: Vec<u64>,
    out_row: Vec<u8>,
}

const STEP_DENOMINATOR: i64 = 2 * TARGET_DPI as i64;
const WEIGHT_BITS: u32 = 12;
const LOBES: i64 = 3;
const TAPS: usize = 2 * LOBES as usize;
const ANGLE_BITS: u32 = 28;
const ANGLE_ONE: i64 = 1 << ANGLE_BITS;
const PI: i64 = 843_314_857;
const _: () = assert!(LOBES * PI <= 3_037_000_499);

fn sine(half_turns: i64) -> i64 {
    let within = half_turns.rem_euclid(2 * ANGLE_ONE);
    let (folded, sign) = if within > ANGLE_ONE {
        (within - ANGLE_ONE, -1)
    } else {
        (within, 1)
    };
    let quarter = folded.min(ANGLE_ONE - folded);
    let angle = quarter * PI / ANGLE_ONE;
    let square = angle * angle / ANGLE_ONE;
    let mut term = angle;
    let mut sum = angle;
    for step in 1..=6 {
        term = -(term * square / ANGLE_ONE) / (2 * step * (2 * step + 1));
        sum += term;
    }
    sign * sum
}

fn kernel(distance: i64) -> i64 {
    let distance = distance.abs();
    if distance >= LOBES * ANGLE_ONE {
        return 0;
    }
    let angle = distance * PI / ANGLE_ONE;
    let square = angle * angle / ANGLE_ONE;
    if square == 0 {
        return ANGLE_ONE;
    }
    let wave = sine(distance) * sine(distance / LOBES) / ANGLE_ONE;
    LOBES * wave * ANGLE_ONE / square
}

#[derive(Clone, Copy, Debug)]
struct Tap {
    near: i32,
    weights: [i32; TAPS],
}

fn tap(center: usize, dpi: u32) -> Tap {
    let t = (2 * center as i64 + 1) * i64::from(dpi) - i64::from(TARGET_DPI);
    let past = t.rem_euclid(STEP_DENOMINATOR) * ANGLE_ONE / STEP_DENOMINATOR;
    let raw: [i64; TAPS] =
        core::array::from_fn(|k| kernel(past + (LOBES - 1 - k as i64) * ANGLE_ONE));
    let total: i64 = raw.iter().sum();
    let mut weights: [i32; TAPS] =
        core::array::from_fn(|k| ((raw[k] << WEIGHT_BITS) / total) as i32);
    weights[LOBES as usize - 1] += (1 << WEIGHT_BITS) - weights.iter().sum::<i32>();
    Tap {
        near: t.div_euclid(STEP_DENOMINATOR) as i32,
        weights,
    }
}

impl Tap {
    fn sources(self, last: usize) -> [usize; TAPS] {
        core::array::from_fn(|k| {
            (self.near + 1 - LOBES as i32 + k as i32).clamp(0, last as i32) as usize
        })
    }

    fn mix(self, values: [u8; TAPS]) -> u8 {
        let sum: i32 = self
            .weights
            .iter()
            .zip(values)
            .map(|(&weight, value)| weight * i32::from(value))
            .sum();
        ((sum + (1 << (WEIGHT_BITS - 1))) >> WEIGHT_BITS).clamp(0, 255) as u8
    }
}

#[derive(Debug)]
struct Up {
    columns: Vec<Tap>,
    rows: [Vec<u8>; TAPS],
    out_row: Vec<u8>,
}

#[derive(Debug)]
enum Mode {
    Pass,
    Down(Down),
    Up(Up),
}

/// Takes the rows of a page one at a time and hands out rows at 300 dpi: a page above it is
/// averaged down by area, and a page below it is enlarged under a Lanczos window over the input
/// pixels around each new one, in fixed point. A page from 200 dpi up that would pass the size
/// limit once enlarged is handed out as it is. It holds a few rows, never the page.
#[derive(Debug)]
pub(crate) struct Resampler {
    spec: PageSpec,
    scale: Scale,
    received: usize,
    emitted: usize,
    mode: Mode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    Pass,
    Down,
    Up,
}

/// Checks a declared page and works out the normalized page its rows are turned into, without
/// holding any memory.
pub(crate) fn scale_of(spec: PageSpec) -> Result<Scale, StageError> {
    plan_of(spec).map(|(scale, _)| scale)
}

fn plan_of(spec: PageSpec) -> Result<(Scale, Plan), StageError> {
    if spec.width == 0 || spec.height == 0 || spec.dpi == 0 {
        return Err(StageError::InvalidPage);
    }
    if spec.width > MAX_SIDE * 8 || spec.height > MAX_SIDE * 8 {
        return Err(StageError::TooLarge);
    }
    let (width, height, dpi, plan) = if spec.dpi > TARGET_DPI {
        let shrink = |size: usize| {
            ((size as u64 * u64::from(TARGET_DPI) + u64::from(spec.dpi) / 2) / u64::from(spec.dpi))
                .max(1) as usize
        };
        (
            shrink(spec.width),
            shrink(spec.height),
            TARGET_DPI,
            Plan::Down,
        )
    } else if spec.dpi < TARGET_DPI {
        let grow = |size: usize| {
            (size as u64 * u64::from(TARGET_DPI) + u64::from(spec.dpi) / 2) / u64::from(spec.dpi)
        };
        let (width, height) = (grow(spec.width), grow(spec.height));
        let fits =
            width <= MAX_SIDE as u64 && height <= MAX_SIDE as u64 && width * height <= MAX_PIXELS;
        if fits {
            (width as usize, height as usize, TARGET_DPI, Plan::Up)
        } else if spec.dpi >= MIN_DPI {
            (spec.width, spec.height, spec.dpi, Plan::Pass)
        } else {
            return Err(StageError::TooLarge);
        }
    } else {
        (spec.width, spec.height, spec.dpi, Plan::Pass)
    };
    if width > MAX_SIDE || height > MAX_SIDE || (width as u64) * (height as u64) > MAX_PIXELS {
        return Err(StageError::TooLarge);
    }
    let scale = Scale {
        input_width: spec.width,
        input_height: spec.height,
        width,
        height,
        dpi,
    };
    Ok((scale, plan))
}

impl Resampler {
    pub(crate) fn new(spec: PageSpec) -> Result<Self, StageError> {
        let (scale, plan) = plan_of(spec)?;
        let width = scale.width;
        let mode = match plan {
            Plan::Pass => Mode::Pass,
            Plan::Down => Mode::Down(Down {
                across: vec![0; width],
                current: vec![0; width],
                next: vec![0; width],
                out_row: vec![0; width],
            }),
            Plan::Up => Mode::Up(Up {
                columns: (0..width).map(|x| tap(x, spec.dpi)).collect(),
                rows: core::array::from_fn(|_| vec![0; width]),
                out_row: vec![0; width],
            }),
        };
        Ok(Self {
            spec,
            scale,
            received: 0,
            emitted: 0,
            mode,
        })
    }

    pub(crate) fn scale(&self) -> Scale {
        self.scale
    }

    /// Takes the next input row and calls `sink` once for each normalized row it completes.
    pub(crate) fn push(
        &mut self,
        row: &[u8],
        sink: &mut impl FnMut(&[u8]),
    ) -> Result<(), StageError> {
        if row.len() != self.spec.width || self.received >= self.spec.height {
            return Err(StageError::BadRows);
        }
        work::add(self.spec.width as u64);
        let y = self.received;
        self.received += 1;
        match &mut self.mode {
            Mode::Pass => {
                self.emitted += 1;
                sink(row);
            }
            Mode::Down(down) => {
                let (w, h) = (self.spec.width, self.spec.height);
                let (ow, oh) = (self.scale.width, self.scale.height);
                for (x, cell) in down.across.iter_mut().enumerate() {
                    let (from, to) = (x * w, (x + 1) * w);
                    let first = from / ow;
                    let last = ((to - 1) / ow).min(w - 1);
                    *cell = (first..=last)
                        .map(|s| overlap(s * ow, (s + 1) * ow, from, to) * u64::from(row[s]))
                        .sum();
                }
                let first = y * oh / h;
                let last = ((y + 1) * oh - 1) / h;
                let weight = overlap(y * oh, (y + 1) * oh, first * h, (first + 1) * h);
                for (sum, &part) in down.current.iter_mut().zip(&down.across) {
                    *sum += weight * part;
                }
                if last != first {
                    let weight = overlap(y * oh, (y + 1) * oh, last * h, (last + 1) * h);
                    for (sum, &part) in down.next.iter_mut().zip(&down.across) {
                        *sum += weight * part;
                    }
                }
                if (y + 1) * oh >= (first + 1) * h {
                    let area = (w * h) as u64;
                    for (out, &sum) in down.out_row.iter_mut().zip(&down.current) {
                        *out = ((sum + area / 2) / area) as u8;
                    }
                    std::mem::swap(&mut down.current, &mut down.next);
                    down.next.fill(0);
                    self.emitted += 1;
                    sink(&down.out_row);
                }
            }
            Mode::Up(up) => {
                work::add(self.scale.width as u64);
                let last_column = self.spec.width - 1;
                for (out, tap) in up.rows[y % TAPS].iter_mut().zip(&up.columns) {
                    *out = tap.mix(tap.sources(last_column).map(|x| row[x]));
                }
                let last_row = self.spec.height - 1;
                while self.emitted < self.scale.height {
                    let tap = tap(self.emitted, self.spec.dpi);
                    let sources = tap.sources(last_row);
                    if sources[TAPS - 1] > y {
                        break;
                    }
                    work::add(self.scale.width as u64);
                    let rows = sources.map(|source| &up.rows[source % TAPS]);
                    for (x, out) in up.out_row.iter_mut().enumerate() {
                        *out = tap.mix(rows.map(|row| row[x]));
                    }
                    self.emitted += 1;
                    sink(&up.out_row);
                }
            }
        }
        Ok(())
    }

    /// Checks that every declared row arrived and every normalized row was handed out.
    pub(crate) fn finish(&self) -> Result<(), StageError> {
        if self.received == self.spec.height && self.emitted == self.scale.height {
            Ok(())
        } else {
            Err(StageError::BadRows)
        }
    }
}

#[cfg(test)]
#[path = "input.test.rs"]
mod tests;
