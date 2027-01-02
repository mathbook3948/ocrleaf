use std::collections::BTreeMap;

use crate::components::Component;
use crate::components::Ink;
use crate::input::Scale;
use crate::orient;
use crate::rules::Rule;
use crate::shapes::FloatBox;
use crate::stats::median;
use crate::stats::weighted_median;
use crate::trig::Frame;
use crate::work;

mod drawing;
mod order;

const PIECE_GAP_PERCENT: f32 = 50.0;
const MERGE_GAP_PERCENT: f32 = 150.0;
const MIN_OVERLAP: f32 = 0.3;
const RULE_REACH: f32 = 3.0;
const COMPACT_GAP_PERCENT: f32 = 25.0;
const COMPACT_SIDE_PERCENT: f32 = 150.0;
const SPLIT_PART_PERCENT: f32 = 80.0;
const SPLIT_BAND_PERCENT: f32 = 125.0;
const SPLIT_PART_MIN_PERCENT: f32 = 25.0;
const MAX_LINE_PERCENT: f32 = 250.0;
const TALL_PERCENT: f32 = 150.0;
const MIN_WORD_LETTERS: u32 = 2;
const MAX_SIZE_RATIO: f32 = 3.0;
const RULE_SLACK: f32 = 0.25;
const MIN_LINE_PIXELS: u32 = 12;
const MIN_LINE_HEIGHT_PERCENT: f32 = 40.0;
const MIN_WIDE_LINE_PERCENT: f32 = 300.0;
const MIN_MEAN_PIECE_PERMILLE: f32 = 20.0;
const LOW_STROKE_HEIGHT_PERCENT: f32 = 20.0;
const LOW_STROKE_WIDTH_PERCENT: (f32, f32) = (30.0, 120.0);
const LOW_STROKE_DROP_PERCENT: f32 = 30.0;
const LOW_STROKE_SLACK_PERCENT: f32 = 20.0;
const RAGGED_PERCENT: u64 = 190;
const SOLID_FILL_PERCENT: u64 = 85;

/// One text line: its box in the deskewed frame, and the box that holds it in input pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Line {
    /// The tight box of the line in the deskewed frame, in normalized pixels.
    pub(crate) frame_box: FloatBox,
    /// The axis-aligned box of the line's corners turned back to the page, in input pixels.
    pub(crate) bounds: FloatBox,
}

#[derive(Clone, Copy, Debug, Default)]
struct Mass {
    pixels: u32,
    edges: u32,
    letters: u32,
    bars: u32,
    marks: u32,
    solids: u32,
}

impl Mass {
    fn of(component: &Component) -> Self {
        let mut mass = Self {
            pixels: component.pixels,
            edges: component.edges,
            ..Self::default()
        };
        match component.ink() {
            Ink::Letter => mass.letters = 1,
            Ink::Bar => mass.bars = 1,
            Ink::Mark => mass.marks = 1,
        }
        let area = u64::from(component.width()) * u64::from(component.height());
        mass.solids = u32::from(100 * u64::from(component.pixels) >= SOLID_FILL_PERCENT * area);
        mass
    }

    fn is_solid_stroke(&self) -> bool {
        self.letters == 0 && self.bars == 1 && self.marks == 0 && self.solids == 1
    }

    fn reads_as_glyphs(&self) -> bool {
        self.letters > 0 || self.bars > self.marks
    }

    fn add(&mut self, other: &Self) {
        self.pixels += other.pixels;
        self.edges += other.edges;
        self.letters += other.letters;
        self.bars += other.bars;
        self.marks += other.marks;
        self.solids += other.solids;
    }
}

#[derive(Clone, Copy, Debug)]
struct Fragment {
    frame_box: FloatBox,
    mass: Mass,
}

struct RuleIndex {
    vertical: Vec<Rule>,
    horizontal: Vec<Rule>,
}

impl RuleIndex {
    fn new(rules: &[Rule]) -> Self {
        let mut vertical: Vec<Rule> = rules.iter().copied().filter(|r| !r.horizontal).collect();
        let mut horizontal: Vec<Rule> = rules.iter().copied().filter(|r| r.horizontal).collect();
        vertical.sort_by_key(|r| (r.position, r.start));
        horizontal.sort_by_key(|r| (r.position, r.start));
        Self {
            vertical,
            horizontal,
        }
    }

    fn vertical_between(&self, from: f32, to: f32, top: f32, bottom: f32) -> bool {
        if to <= from {
            return false;
        }
        let first = self
            .vertical
            .partition_point(|r| (r.position as f32) < from - RULE_REACH);
        self.vertical[first..]
            .iter()
            .take_while(|r| (r.position as f32) <= to + RULE_REACH)
            .any(|r| (r.start as f32) < bottom && (r.end as f32) > top)
    }

    fn horizontal_across(&self, from: f32, to: f32, top: f32, bottom: f32) -> bool {
        let slack = (to - from) * RULE_SLACK;
        let first = self
            .horizontal
            .partition_point(|r| (r.position as f32) < top);
        self.horizontal[first..]
            .iter()
            .take_while(|r| (r.position as f32) <= bottom)
            .inspect(|_| work::add(1))
            .any(|r| (r.start as f32) <= from + slack && (r.end as f32) >= to - slack)
    }
}

fn frame_boxes(text: &[Component], frame: Frame) -> Vec<(FloatBox, Mass)> {
    let (sin, cos) = (
        frame.sin_q16().abs() as f32 / 65536.0,
        frame.cos_q16() as f32 / 65536.0,
    );
    let det = cos * cos - sin * sin;
    text.iter()
        .map(|component| {
            work::add(1);
            let (outer_w, outer_h) = (component.width() as f32, component.height() as f32);
            let (cx, cy) = (
                (component.x0 + component.x1) as f32 / 2.0,
                (component.y0 + component.y1) as f32 / 2.0,
            );
            let (fx, fy) = frame.to_frame(cx, cy);
            let (w, h) = if det > 0.25 {
                (
                    ((outer_w * cos - outer_h * sin) / det).clamp(1.0, outer_w),
                    ((outer_h * cos - outer_w * sin) / det).clamp(1.0, outer_h),
                )
            } else {
                (outer_w * 0.7, outer_h * 0.7)
            };
            (
                FloatBox {
                    x0: fx - w / 2.0,
                    y0: fy - h / 2.0,
                    x1: fx + w / 2.0,
                    y1: fy + h / 2.0,
                },
                Mass::of(component),
            )
        })
        .collect()
}

fn sorted_by_left(items: &[(FloatBox, Mass)]) -> Vec<usize> {
    let Some(low) = items.iter().map(|(b, _)| b.x0.floor() as i64).min() else {
        return Vec::new();
    };
    let high = items
        .iter()
        .map(|(b, _)| b.x0.floor() as i64)
        .max()
        .unwrap_or(low);
    let mut starts = vec![0u32; (high - low + 2) as usize];
    for (item, _) in items {
        starts[(item.x0.floor() as i64 - low) as usize + 1] += 1;
    }
    for index in 1..starts.len() {
        starts[index] += starts[index - 1];
    }
    work::add((items.len() + starts.len()) as u64);
    let mut order = vec![0usize; items.len()];
    for (index, (item, _)) in items.iter().enumerate() {
        let slot = &mut starts[(item.x0.floor() as i64 - low) as usize];
        order[*slot as usize] = index;
        *slot += 1;
    }
    order
}

/// Whether a line may take a stacked band that holds the lower or upper half of its glyphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bands {
    /// Halves are joined, for lines that are read.
    Join,
    /// Halves stay apart, for lines that only judge an orientation, since joining stacked
    /// halves rebuilds sideways glyphs out of their strokes as readily as it rebuilds a line.
    Apart,
}

fn is_compact(a: &FloatBox, b: &FloatBox, em: f32, bands: Bands) -> bool {
    let gap_x = (a.x0.max(b.x0) - a.x1.min(b.x1)).max(0.0);
    let gap_y = (a.y0.max(b.y0) - a.y1.min(b.y1)).max(0.0);
    let union = a.union(b);
    let limit = em * COMPACT_GAP_PERCENT / 100.0;
    let side = em * COMPACT_SIDE_PERCENT / 100.0;
    let glyph =
        gap_x <= limit && gap_y <= limit && union.x1 - union.x0 <= side && union.height() <= side;
    glyph || (bands == Bands::Join && is_split_band(a, b, em))
}

fn is_split_band(a: &FloatBox, b: &FloatBox, em: f32) -> bool {
    let gap_y = (a.y0.max(b.y0) - a.y1.min(b.y1)).max(0.0);
    let shared_x = a.x1.min(b.x1) - a.x0.max(b.x0);
    let narrower = (a.x1 - a.x0).min(b.x1 - b.x0);
    let part = em * SPLIT_PART_PERCENT / 100.0;
    let least = em * SPLIT_PART_MIN_PERCENT / 100.0;
    let nested = a.vertical_overlap(b) > 0.0;
    let is_band = |height: f32| height >= least && (height < part || nested);
    gap_y <= em * COMPACT_GAP_PERCENT / 100.0
        && shared_x * 2.0 >= narrower
        && is_band(a.height())
        && is_band(b.height())
        && a.union(b).height() <= em * SPLIT_BAND_PERCENT / 100.0
}

fn is_underscore_after(line: &FloatBox, stroke: &FloatBox) -> bool {
    let share = |part: f32| part * 100.0 / line.height().max(1.0);
    let width = stroke.x1 - stroke.x0;
    let (narrow, wide) = LOW_STROKE_WIDTH_PERCENT;
    share(stroke.height()) <= LOW_STROKE_HEIGHT_PERCENT
        && (narrow..=wide).contains(&share(width))
        && stroke.y0 >= line.y0 + line.height() / 2.0
        && share(stroke.y0 - line.y1) <= LOW_STROKE_DROP_PERCENT
        && line.x1 <= stroke.x0 + width * LOW_STROKE_SLACK_PERCENT / 100.0
}

fn is_under_a_glyph(
    stroke: &FloatBox,
    later: &[usize],
    items: &[(FloatBox, Mass)],
    reach: f32,
) -> bool {
    let end = stroke.x1 - (stroke.x1 - stroke.x0) * LOW_STROKE_SLACK_PERCENT / 100.0;
    later
        .iter()
        .map(|&index| items[index].0)
        .take_while(|item| item.x0 < end)
        .inspect(|_| work::add(1))
        .any(|item| item.y0 < stroke.y0 && item.y1 > stroke.y0 - reach)
}

fn group(
    items: &[(FloatBox, Mass)],
    rules: &RuleIndex,
    typical: f32,
    gap_percent: f32,
    glyph_size: Option<f32>,
    art_size: Option<f32>,
    bands: Bands,
) -> Vec<Fragment> {
    let gap = typical * gap_percent / 100.0;
    let bucket = (typical * 2.0).max(8.0);
    let mut slab: Vec<Fragment> = Vec::new();
    let mut alive: Vec<bool> = Vec::new();
    let mut buckets: BTreeMap<i32, Vec<u32>> = BTreeMap::new();
    let mut matches: Vec<(u32, f32)> = Vec::new();
    let order = sorted_by_left(items);
    for (at, &index) in order.iter().enumerate() {
        work::add(1);
        let (item, mass) = items[index];
        let key = (((item.y0 + item.y1) / 2.0) / bucket).floor() as i32;
        matches.clear();
        for neighbour in key - 1..=key + 1 {
            let Some(list) = buckets.get_mut(&neighbour) else {
                continue;
            };
            list.retain(|&id| {
                alive[id as usize] && item.x0 - slab[id as usize].frame_box.x1 <= gap
            });
            for &id in list.iter() {
                work::add(1);
                let fragment = &slab[id as usize];
                let smaller = fragment.frame_box.height().min(item.height()).max(1.0);
                let ratio = fragment.frame_box.vertical_overlap(&item) / smaller;
                let blocked = rules.vertical_between(
                    fragment.frame_box.x1,
                    item.x0,
                    fragment.frame_box.y0.max(item.y0),
                    fragment.frame_box.y1.min(item.y1),
                );
                let compact =
                    glyph_size.is_some_and(|em| is_compact(&fragment.frame_box, &item, em, bands));
                let stacked = art_size.is_some_and(|em| {
                    let small_letters = if fragment.frame_box.height() >= item.height() {
                        mass.letters
                    } else {
                        fragment.mass.letters
                    };
                    let larger = fragment.frame_box.height().max(item.height());
                    fragment.frame_box.union(&item).height() > em * MAX_LINE_PERCENT / 100.0
                        || (larger > em * TALL_PERCENT / 100.0
                            && smaller >= em * MIN_LINE_HEIGHT_PERCENT / 100.0
                            && larger > smaller * MAX_SIZE_RATIO
                            && small_letters >= MIN_WORD_LETTERS)
                });
                let underscore = is_underscore_after(&fragment.frame_box, &item)
                    && !is_under_a_glyph(
                        &item,
                        &order[at + 1..],
                        items,
                        fragment.frame_box.height(),
                    );
                if ((ratio >= MIN_OVERLAP && !stacked) || compact || underscore) && !blocked {
                    matches.push((id, ratio));
                }
            }
        }
        let Some(&(keeper, _)) = matches
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        else {
            alive.push(true);
            slab.push(Fragment {
                frame_box: item,
                mass,
            });
            buckets.entry(key).or_default().push(slab.len() as u32 - 1);
            continue;
        };
        let mut merged = Fragment {
            frame_box: item,
            mass,
        };
        for &(id, _) in &matches {
            let other = slab[id as usize];
            merged.frame_box = merged.frame_box.union(&other.frame_box);
            merged.mass.add(&other.mass);
            alive[id as usize] = false;
        }
        alive[keeper as usize] = true;
        slab[keeper as usize] = merged;
    }
    slab.into_iter()
        .zip(alive)
        .filter_map(|(fragment, alive)| alive.then_some(fragment))
        .collect()
}

fn split_runs(
    order: &[usize],
    fragments: &[Fragment],
    start: impl Fn(&Fragment) -> f32,
    end: impl Fn(&Fragment) -> f32,
    gap_at: impl Fn(f32, f32, usize) -> bool,
) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut reach = f32::MIN;
    for (position, &index) in order.iter().enumerate() {
        work::add(1);
        let fragment = &fragments[index];
        if position > 0 && gap_at(reach, start(fragment), position) {
            groups.push(Vec::new());
        }
        if groups.is_empty() {
            groups.push(Vec::new());
        }
        if let Some(last) = groups.last_mut() {
            last.push(index);
        }
        reach = if position == 0 {
            end(fragment)
        } else {
            reach.max(end(fragment))
        };
    }
    groups
}

pub(crate) fn to_input_bounds(frame_box: &FloatBox, frame: Frame, scale: Scale) -> FloatBox {
    let corners = [
        (frame_box.x0, frame_box.y0),
        (frame_box.x1, frame_box.y0),
        (frame_box.x1, frame_box.y1),
        (frame_box.x0, frame_box.y1),
    ]
    .map(|(x, y)| {
        let (vx, vy) = frame.to_image(x, y);
        let (px, py) = orient::turn_point_back(vx, vy, frame.quarter(), scale);
        scale.to_input(px, py)
    });
    let first = FloatBox {
        x0: corners[0].0,
        y0: corners[0].1,
        x1: corners[0].0,
        y1: corners[0].1,
    };
    corners[1..].iter().fold(first, |acc, &(x, y)| {
        acc.union(&FloatBox {
            x0: x,
            y0: y,
            x1: x,
            y1: y,
        })
    })
}

/// Groups the text components into lines and orders them for reading.
///
/// Component boxes are turned into the deskewed frame mathematically, never as pixels. Left to
/// right, a component joins the open line it overlaps vertically by half unless a gap wider than
/// about a character, or a rule across the gap, separates them, which also keeps syllables that
/// broke into several components in one line. With `bands` joined, a line also takes a group
/// stacked over or under it with a small gap, when both are shorter than a glyph and together
/// about one glyph tall, as the upper parts and the finals of a short line of Hangul syllables
/// that all carry a final are. The lines are ordered by a recursive cut in the
/// manner of Nagy and Seth: columns first, where a white gap crosses no horizontal rule, then
/// bands from top to bottom.
pub(crate) fn build_lines(
    text: &[Component],
    drawing: &[Component],
    rules: &[Rule],
    frame: Frame,
    scale: Scale,
    bands: Bands,
) -> Vec<Line> {
    if text.is_empty() {
        return Vec::new();
    }
    let items = frame_boxes(text, frame);
    let piece = median(text.iter().map(Component::height)).max(scale.pixels(8)) as f32;
    let index = RuleIndex::new(rules);
    let pieces: Vec<(FloatBox, Mass)> =
        group(&items, &index, piece, PIECE_GAP_PERCENT, None, None, bands)
            .into_iter()
            .map(|f| (f.frame_box, f.mass))
            .collect();
    let min_pixels = MIN_LINE_PIXELS * scale.dpi * scale.dpi / 90_000;
    let em_of = |parts: &[(FloatBox, Mass)]| {
        weighted_median(
            parts
                .iter()
                .map(|(b, mass)| (b.height() as u32, mass.pixels)),
        )
        .max(scale.pixels(8)) as f32
    };
    let floor = scale.pixels(8) as f32;
    let measured = |em: f32| (em > floor).then_some(em);
    let first_em = em_of(&pieces);
    let phrases: Vec<(FloatBox, Mass)> = group(
        &pieces,
        &index,
        first_em,
        MERGE_GAP_PERCENT,
        Some(first_em),
        measured(first_em),
        bands,
    )
    .into_iter()
    .map(|f| (f.frame_box, f.mass))
    .collect();
    let typical = em_of(&phrases);
    let fragments: Vec<Fragment> = group(
        &pieces,
        &index,
        typical,
        MERGE_GAP_PERCENT,
        Some(typical),
        measured(typical),
        bands,
    )
    .into_iter()
    .filter(|f| {
        let (width, height) = (f.frame_box.x1 - f.frame_box.x0, f.frame_box.height());
        let pieces = (f.mass.letters + f.mass.bars + f.mass.marks).max(1);
        let mean_piece = f.mass.pixels as f32 / pieces as f32;
        f.mass.pixels >= min_pixels.max(3)
            && !(mean_piece * 1000.0 < typical * typical * MIN_MEAN_PIECE_PERMILLE
                && u64::from(f.mass.edges) * 100 >= RAGGED_PERCENT * u64::from(f.mass.pixels))
            && (height >= typical * MIN_LINE_HEIGHT_PERCENT / 100.0
                || width >= typical * MIN_WIDE_LINE_PERCENT / 100.0)
    })
    .collect();
    let drawing_boxes: Vec<FloatBox> = frame_boxes(drawing, frame)
        .into_iter()
        .map(|(b, _)| b)
        .collect();
    let fragments = drawing::text_groups(fragments, &drawing_boxes, typical);
    order::reading_order(&fragments, &index, typical)
        .into_iter()
        .map(|position| {
            let frame_box = fragments[position].frame_box;
            Line {
                frame_box,
                bounds: to_input_bounds(&frame_box, frame, scale),
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "lines.test.rs"]
mod tests;
