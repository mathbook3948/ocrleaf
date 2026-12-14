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

#[derive(Debug)]
struct Up {
    factor: usize,
    previous: Vec<u8>,
    current: Vec<u8>,
    out_row: Vec<u8>,
}

#[derive(Debug)]
enum Mode {
    Pass,
    Down(Down),
    Up(Up),
}

/// Takes the rows of a page one at a time and hands out rows at a resolution between 200 and 300
/// dpi: a page above 300 dpi is averaged down by area, and a page below 200 dpi is enlarged by a
/// whole factor with bilinear interpolation. It holds a few rows, never the page.
#[derive(Debug)]
pub(crate) struct Resampler {
    spec: PageSpec,
    scale: Scale,
    received: usize,
    emitted: usize,
    mode: Mode,
}

impl Resampler {
    pub(crate) fn new(spec: PageSpec) -> Result<Self, StageError> {
        if spec.width == 0 || spec.height == 0 || spec.dpi == 0 {
            return Err(StageError::InvalidPage);
        }
        if spec.width > MAX_SIDE * 8 || spec.height > MAX_SIDE * 8 {
            return Err(StageError::TooLarge);
        }
        let (width, height, dpi, mode) = if spec.dpi > TARGET_DPI {
            let shrink = |size: usize| {
                ((size as u64 * u64::from(TARGET_DPI) + u64::from(spec.dpi) / 2)
                    / u64::from(spec.dpi))
                .max(1) as usize
            };
            let (width, height) = (shrink(spec.width), shrink(spec.height));
            let down = Down {
                across: vec![0; width],
                current: vec![0; width],
                next: vec![0; width],
                out_row: vec![0; width],
            };
            (width, height, TARGET_DPI, Mode::Down(down))
        } else if spec.dpi < MIN_DPI {
            let factor = (MIN_DPI as usize).div_ceil(spec.dpi as usize);
            let width = spec.width.saturating_mul(factor);
            let height = spec.height.saturating_mul(factor);
            if width > MAX_SIDE || height > MAX_SIDE {
                return Err(StageError::TooLarge);
            }
            let up = Up {
                factor,
                previous: vec![0; width],
                current: vec![0; width],
                out_row: vec![0; width],
            };
            (width, height, spec.dpi * factor as u32, Mode::Up(up))
        } else {
            (spec.width, spec.height, spec.dpi, Mode::Pass)
        };
        if width > MAX_SIDE || height > MAX_SIDE || (width as u64) * (height as u64) > MAX_PIXELS {
            return Err(StageError::TooLarge);
        }
        Ok(Self {
            spec,
            scale: Scale {
                input_width: spec.width,
                input_height: spec.height,
                width,
                height,
                dpi,
            },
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
        work::add(self.scale.width as u64);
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
                let factor = up.factor as i64;
                let last = self.spec.width - 1;
                for (x, out) in up.current.iter_mut().enumerate() {
                    let t = 2 * x as i64 + 1 - factor;
                    let left = t.div_euclid(2 * factor).clamp(0, last as i64) as usize;
                    let right = (t.div_euclid(2 * factor) + 1).clamp(0, last as i64) as usize;
                    let weight = t.rem_euclid(2 * factor);
                    *out = ((i64::from(row[left]) * (2 * factor - weight)
                        + i64::from(row[right]) * weight
                        + factor)
                        / (2 * factor)) as u8;
                }
                let rows = self.spec.height as i64 - 1;
                while self.emitted < self.scale.height {
                    let t = 2 * self.emitted as i64 + 1 - factor;
                    let above = t.div_euclid(2 * factor);
                    let top = above.clamp(0, rows) as usize;
                    let bottom = (above + 1).clamp(0, rows) as usize;
                    if bottom > y {
                        break;
                    }
                    let weight = t.rem_euclid(2 * factor);
                    let upper = if top == y { &up.current } else { &up.previous };
                    for ((out, &a), &b) in up.out_row.iter_mut().zip(upper).zip(&up.current) {
                        *out = ((i64::from(a) * (2 * factor - weight)
                            + i64::from(b) * weight
                            + factor)
                            / (2 * factor)) as u8;
                    }
                    self.emitted += 1;
                    sink(&up.out_row);
                }
                std::mem::swap(&mut up.previous, &mut up.current);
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
