use crate::bitmap::BitPage;
use crate::input::Scale;
use crate::lattice;
use crate::lines::Bands;
use crate::lines::Line;
use crate::pipeline;
use crate::pipeline::Layout;
use crate::reader::Engine;
use crate::reader::GLYPH_REJECT;
use crate::reader::layout_frame;
use crate::rules::Split;

const ORIENTATION_LINES: usize = 6;
const ORIENTATION_GLYPHS: usize = 5;
const ORIENTATION_KEEP_PERCENT: u64 = 90;
const ORIENTATION_TURNED_PERCENT: u64 = 80;
const ORIENTATION_DECISIVE_PERCENT: u64 = 75;
const ORIENTATION_CONFIDENT_COST: i64 = 2500;
const ORIENTATION_SURE_PERCENT: u64 = 50;

impl Engine<'_> {
    fn orientation_score(&mut self, bits: &BitPage, layout: &Layout) -> OrientationScore {
        let frame = layout_frame(layout);
        let lines = &layout.lines;
        if lines.is_empty() {
            return OrientationScore::NONE;
        }
        let reject = GLYPH_REJECT;
        let (mut total, mut count, mut confident) = (0i64, 0i64, 0u32);
        for line in longest_lines(lines) {
            let segmented = lattice::segment(bits, frame, &line.frame_box, layout.scale);
            let weights = self.weights(segmented.height);
            let mut taken = 0;
            for edge in lattice::edges(&segmented, false) {
                if taken == ORIENTATION_GLYPHS {
                    break;
                }
                if edge.width() < (segmented.height / 6).max(2) {
                    continue;
                }
                if let Some(recognition) = self.recognizer.recognize(bits, frame, edge.region()) {
                    let cost = weights.distance(recognition.shortlist[0].distance);
                    total += cost.min(2 * reject);
                    confident += u32::from(cost <= ORIENTATION_CONFIDENT_COST);
                    count += 1;
                    taken += 1;
                }
            }
        }
        OrientationScore {
            total,
            count,
            confident,
        }
    }

    /// Decides how many quarter turns the page needs to read upright, by recognizing a few
    /// glyphs of the longest lines in each of the four orientations and keeping the one whose
    /// glyphs match their templates best, where a glyph that an orientation cannot supply, counted
    /// against the orientation that supplies the most on this page, costs as much as noise, so
    /// that sideways lines of single glyphs cannot win on the few they read well, while a short
    /// page is not diluted by slots that no orientation can fill. A page leaves upright only for an orientation that matches better on average, by a margin
    /// per glyph as well as in total, and also has more glyphs that match their templates closely or matches by a wide margin, and
    /// only if its glyphs match clearly better than noise, because a page whose strokes were
    /// broken before it got here matches every orientation about as badly, and an average alone
    /// lets noise win by a small margin. The orientation is judged on lines that keep stacked half
    /// bands apart, and the lines of the chosen one are then grouped again with them joined. The
    /// page is never turned, only the way it is looked up.
    pub(crate) fn choose_orientation(
        &mut self,
        bits: &BitPage,
        split: &Split,
        scale: Scale,
    ) -> (u8, Layout) {
        let quarter = self.judge_orientation(bits, split, scale);
        let layout = pipeline::layout_of(bits, split, scale, quarter, Bands::Join);
        (quarter, layout)
    }

    fn judge_orientation(&mut self, bits: &BitPage, split: &Split, scale: Scale) -> u8 {
        let upright = pipeline::layout_of(bits, split, scale, 0, Bands::Apart);
        let upright_score = self.orientation_score(bits, &upright);
        drop(upright);
        let reject = GLYPH_REJECT as u64;
        if upright_score.cost(upright_score.count) <= reject / 100 * ORIENTATION_SURE_PERCENT {
            return 0;
        }
        let mut turned = Vec::with_capacity(3);
        for quarter in 1..4u8 {
            let layout = pipeline::layout_of(bits, split, scale, quarter, Bands::Apart);
            turned.push((quarter, self.orientation_score(bits, &layout)));
        }
        let slots = turned
            .iter()
            .map(|held| held.1.count)
            .fold(upright_score.count, i64::max);
        let upright_cost = upright_score.cost(slots);
        let best = turned.into_iter().min_by_key(|held| held.1.cost(slots));
        match best {
            Some((quarter, score))
                if score.cost(slots) < upright_cost / 100 * ORIENTATION_KEEP_PERCENT
                    && score.cost(slots) <= reject / 100 * ORIENTATION_TURNED_PERCENT
                    && (upright_score.count == 0
                        || score.total * upright_score.count * 100
                            < upright_score.total
                                * score.count
                                * ORIENTATION_KEEP_PERCENT as i64)
                    && (score.confident > upright_score.confident
                        || score.cost(slots)
                            < upright_cost / 100 * ORIENTATION_DECISIVE_PERCENT) =>
            {
                quarter
            }
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
struct OrientationScore {
    total: i64,
    count: i64,
    confident: u32,
}

impl OrientationScore {
    const NONE: Self = Self {
        total: 0,
        count: 0,
        confident: 0,
    };

    fn cost(self, slots: i64) -> u64 {
        if self.count == 0 {
            return u64::MAX;
        }
        let slots = slots.clamp(1, (ORIENTATION_LINES * ORIENTATION_GLYPHS) as i64);
        let missing = (slots - self.count).max(0);
        ((self.total + missing * 2 * GLYPH_REJECT) / slots.max(self.count)) as u64
    }
}

fn longest_lines(lines: &[Line]) -> impl Iterator<Item = &Line> {
    let width = |line: &Line| line.frame_box.x1 - line.frame_box.x0;
    let mut longest: [Option<&Line>; ORIENTATION_LINES] = [None; ORIENTATION_LINES];
    for line in lines {
        let found = longest
            .iter()
            .position(|slot| slot.is_none_or(|held| width(held) < width(line)));
        if let Some(at) = found {
            longest[at..].rotate_right(1);
            longest[at] = Some(line);
        }
    }
    longest.into_iter().flatten()
}
