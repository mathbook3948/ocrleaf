use crate::components::Component;
use crate::components::Ink;
use crate::input::Scale;
use crate::stats::median;
use crate::trig::sin_cos_q16;
use crate::work;

const COARSE_LIMIT_DEGREES: i32 = 45;
const FINE_STEP_MILLI: i32 = 100;
const BIN_SHIFT: u32 = 18;
const MAX_POINTS: usize = 60_000;
const MIN_HEIGHT_PERCENT: u32 = 60;
const MIN_LETTERS: usize = 16;

/// The skew of a page in thousandths of a degree, within -45000 to 45000.
///
/// The angle is the direction of the text baselines measured on screen with y growing downward,
/// so a positive angle means the baselines run down to the right. This matches the clockwise
/// angle the corpus rotates a page by, so a page rotated by `r` degrees has skew `r`. A page
/// turned a quarter turn or more cannot be told apart from its upright form here, since the
/// angle is only searched within 45 degrees either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Skew {
    pub(crate) milli_degrees: i32,
}

impl Skew {
    pub(crate) fn degrees(&self) -> f32 {
        self.milli_degrees as f32 / 1000.0
    }
}

struct Projection {
    points: Vec<(i64, i64)>,
    offset: i64,
    bins: Vec<u32>,
}

impl Projection {
    fn score(&mut self, milli_degrees: i32) -> u64 {
        let (sin, cos) = sin_cos_q16(milli_degrees);
        let (sin, cos) = (i64::from(sin), i64::from(cos));
        self.bins.fill(0);
        work::add(self.points.len() as u64 + 1);
        let mut score = 0u64;
        for &(x, y) in &self.points {
            let across = y * cos - x * sin + self.offset;
            let bin = (across >> BIN_SHIFT).max(0) as usize;
            let bin = bin.min(self.bins.len() - 1);
            score += 2 * u64::from(self.bins[bin]) + 1;
            self.bins[bin] += 1;
        }
        score
    }
}

/// Estimates the skew of the text with the projection profile method of Postl and Baird. The
/// bottom center of every glyph-sized component that has the shape of a letter, or of every
/// component when the page holds hardly any letters, is projected onto the axis across the text for
/// each candidate angle, and the angle whose projection has the sharpest peaks, measured by the
/// sum of squared bin counts, wins. It searches whole degrees from -45 to 45, then tenths of a
/// degree around the best, and finishes with a parabola through the best tenth and its two
/// neighbours.
pub(crate) fn estimate(text: &[Component], scale: Scale) -> Skew {
    let letters = text.iter().filter(|c| c.ink() == Ink::Letter).count();
    let votes = |c: &&Component| letters < MIN_LETTERS || c.ink() == Ink::Letter;
    let typical = median(text.iter().filter(votes).map(Component::height));
    let floor = typical * MIN_HEIGHT_PERCENT / 100;
    let eligible: Vec<&Component> = text
        .iter()
        .filter(votes)
        .filter(|c| c.height() >= floor)
        .collect();
    let stride = eligible.len().div_ceil(MAX_POINTS).max(1);
    let points: Vec<(i64, i64)> = eligible
        .iter()
        .step_by(stride)
        .map(|c| (i64::from(c.x0 + c.x1) / 2, i64::from(c.y1)))
        .collect();
    if points.len() < 2 {
        return Skew::default();
    }
    let extent = (2 * scale.width + scale.height) as i64;
    let mut projection = Projection {
        points,
        offset: (scale.width as i64 + 1) << 16,
        bins: vec![0; ((extent + 4) as usize >> (BIN_SHIFT - 16)) + 4],
    };
    let mut best = 0i32;
    let mut best_score = projection.score(0);
    for step in 1..=COARSE_LIMIT_DEGREES {
        for angle in [step * 1000, -step * 1000] {
            let score = projection.score(angle);
            if score > best_score {
                best = angle;
                best_score = score;
            }
        }
    }
    let center = best;
    let mut fine_best = center;
    let mut fine_score = best_score;
    for step in -10..=10 {
        let angle = center + step * FINE_STEP_MILLI;
        if step == 0 || angle.abs() > COARSE_LIMIT_DEGREES * 1000 {
            continue;
        }
        let score = projection.score(angle);
        if score > fine_score {
            fine_best = angle;
            fine_score = score;
        }
    }
    let below = projection.score((fine_best - FINE_STEP_MILLI).max(-COARSE_LIMIT_DEGREES * 1000));
    let above = projection.score((fine_best + FINE_STEP_MILLI).min(COARSE_LIMIT_DEGREES * 1000));
    let curvature = below as f64 - 2.0 * fine_score as f64 + above as f64;
    let shift = if curvature < 0.0 {
        let offset = 0.5 * (below as f64 - above as f64) / curvature;
        (offset.clamp(-0.5, 0.5) * f64::from(FINE_STEP_MILLI)).round() as i32
    } else {
        0
    };
    Skew {
        milli_degrees: fine_best + shift,
    }
}

#[cfg(test)]
#[path = "skew.test.rs"]
mod tests;
