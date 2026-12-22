use crate::bitmap::BitPage;
use crate::budget::Exceeded;
use crate::budget::Governor;
use crate::input::Scale;
use crate::lines::Bands;
use crate::lines::Line;
use crate::pipeline;
use crate::pipeline::Layout;
use crate::reader::Engine;
use crate::reader::GLYPH_REJECT;
use crate::reader::PageBudget;
use crate::reader::ReadOptions;
use crate::reader::Sheet;
use crate::reader::layout_frame;
use crate::rules::Split;
use crate::shapes::FloatBox;

const ORIENTATION_LINES: usize = 6;
const ORIENTATION_REACH: f32 = 12.0;
const ORIENTATION_KEEP_PERCENT: u64 = 90;
const ORIENTATION_TURNED_PERCENT: u64 = 80;
const ORIENTATION_DECISIVE_PERCENT: u64 = 75;
const ORIENTATION_CONFIDENT_COST: i64 = 2500;
const ORIENTATION_SURE_PERCENT: u64 = 50;

impl Engine<'_> {
    fn orientation_score(
        &mut self,
        governor: &mut Governor,
        bits: &BitPage,
        layout: &Layout,
    ) -> Result<OrientationScore, Exceeded> {
        let sheet = Sheet {
            bits,
            frame: layout_frame(layout),
            scale: layout.scale,
        };
        let options = ReadOptions {
            language_model: false,
            ..ReadOptions::default()
        };
        let reject = GLYPH_REJECT;
        let mut budget = PageBudget::new();
        let mut score = OrientationScore::NONE;
        for line in longest_lines(&layout.lines) {
            let probe = start_of(line);
            let height = (probe.frame_box.y1 - probe.frame_box.y0) as i32;
            let weights = self.weights(height);
            let read = self.read_line_words(governor, &mut budget, sheet, &probe, options);
            let (words, held) = match read {
                Ok(read) => read,
                Err(Exceeded::Memory) => {
                    governor.spend()?;
                    score.skipped = true;
                    continue;
                }
                Err(exceeded) => return Err(exceeded),
            };
            for (word, _) in &words {
                let thinnest = (height / 6).max(2) as u32;
                if word.width_sum / word.chars.max(1) < thinnest {
                    continue;
                }
                let mean = word.distance_sum / u64::from(word.chars.max(1));
                let cost = weights.distance(u32::try_from(mean).unwrap_or(u32::MAX));
                let chars = i64::from(word.chars);
                score.total += cost.min(2 * reject) * chars;
                score.count += chars;
                if cost <= ORIENTATION_CONFIDENT_COST {
                    score.confident += word.chars;
                }
            }
            governor.release(held);
            governor.spend()?;
        }
        Ok(score)
    }

    /// Decides how many quarter turns the page needs to read upright, by reading the start of
    /// the longest lines in each of the four orientations, without the language model, and
    /// keeping the one whose characters match their templates best. A character as thin as a
    /// bar is left out, since a text line seen from its side is a bar too. A line that the
    /// memory limit cannot hold is left out as well, and a page that lost an upright line this
    /// way stays upright, since the lines it lost would count against upright alone. The best orientation wins, where a glyph that an orientation cannot supply, counted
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
        governor: &mut Governor,
        bits: &BitPage,
        split: &Split,
        scale: Scale,
    ) -> Result<(u8, Layout), Exceeded> {
        let quarter = self.judge_orientation(governor, bits, split, scale)?;
        let layout = pipeline::layout_of(bits, split, scale, quarter, Bands::Join);
        Ok((quarter, layout))
    }

    fn judge_orientation(
        &mut self,
        governor: &mut Governor,
        bits: &BitPage,
        split: &Split,
        scale: Scale,
    ) -> Result<u8, Exceeded> {
        let upright = pipeline::layout_of(bits, split, scale, 0, Bands::Apart);
        let upright_score = self.orientation_score(governor, bits, &upright)?;
        drop(upright);
        let reject = GLYPH_REJECT as u64;
        if upright_score.skipped
            || upright_score.cost(upright_score.count) <= reject / 100 * ORIENTATION_SURE_PERCENT
        {
            return Ok(0);
        }
        let mut turned = Vec::with_capacity(3);
        for quarter in 1..4u8 {
            let layout = pipeline::layout_of(bits, split, scale, quarter, Bands::Apart);
            turned.push((quarter, self.orientation_score(governor, bits, &layout)?));
        }
        let slots = turned
            .iter()
            .map(|held| held.1.count)
            .fold(upright_score.count, i64::max);
        let upright_cost = upright_score.cost(slots);
        let best = turned.into_iter().min_by_key(|held| held.1.cost(slots));
        Ok(match best {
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
        })
    }
}

#[derive(Clone, Copy)]
struct OrientationScore {
    total: i64,
    count: i64,
    confident: u32,
    skipped: bool,
}

impl OrientationScore {
    const NONE: Self = Self {
        total: 0,
        count: 0,
        confident: 0,
        skipped: false,
    };

    fn cost(self, slots: i64) -> u64 {
        if self.count == 0 {
            return u64::MAX;
        }
        let slots = slots.max(1);
        let missing = (slots - self.count).max(0);
        ((self.total + missing * 2 * GLYPH_REJECT) / slots.max(self.count)) as u64
    }
}

fn start_of(line: &Line) -> Line {
    let frame_box = line.frame_box;
    let reach = (frame_box.y1 - frame_box.y0) * ORIENTATION_REACH;
    Line {
        frame_box: FloatBox {
            x1: frame_box.x1.min(frame_box.x0 + reach),
            ..frame_box
        },
        bounds: line.bounds,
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
