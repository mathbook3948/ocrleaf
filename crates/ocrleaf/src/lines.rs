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

const PIECE_GAP_PERCENT: f32 = 50.0;
const MERGE_GAP_PERCENT: f32 = 150.0;
const COLUMN_GAP_PERCENT: f32 = 200.0;
const MIN_OVERLAP: f32 = 0.3;
const BAND_TOLERANCE_PERCENT: f32 = 20.0;
const RULE_REACH: f32 = 3.0;
const COMPACT_GAP_PERCENT: f32 = 25.0;
const COMPACT_SIDE_PERCENT: f32 = 150.0;
const NEIGHBOUR_REACH_PERCENT: f32 = 700.0;
const MAX_LINE_PERCENT: f32 = 250.0;
const TALL_PERCENT: f32 = 150.0;
const MIN_WORD_LETTERS: u32 = 2;
const MAX_SIZE_RATIO: f32 = 3.0;
const MAX_CUT_DEPTH: u32 = 32;
const RULE_SLACK: f32 = 0.25;
const GUTTER_PERCENT: f32 = 50.0;
const MIN_LINE_PIXELS: u32 = 12;
const MIN_LINE_HEIGHT_PERCENT: f32 = 40.0;
const MIN_WIDE_LINE_PERCENT: f32 = 300.0;
const MIN_MEAN_PIECE_PERMILLE: f32 = 20.0;
const RAGGED_PERCENT: u64 = 190;
const SOLID_FILL_PERCENT: u64 = 85;
const SERIES_MIN: usize = 3;
const SERIES_EDGE_PERCENT: f32 = 10.0;
const SERIES_SIZE_PERCENT: f32 = 25.0;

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

#[derive(Clone, Copy, Debug, Default)]
struct Neighbours {
    glyphs: i64,
    junk: i64,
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

fn is_compact(a: &FloatBox, b: &FloatBox, em: f32) -> bool {
    let gap_x = (a.x0.max(b.x0) - a.x1.min(b.x1)).max(0.0);
    let gap_y = (a.y0.max(b.y0) - a.y1.min(b.y1)).max(0.0);
    let union = a.union(b);
    let limit = em * COMPACT_GAP_PERCENT / 100.0;
    let side = em * COMPACT_SIDE_PERCENT / 100.0;
    gap_x <= limit && gap_y <= limit && union.x1 - union.x0 <= side && union.height() <= side
}

fn group(
    items: &[(FloatBox, Mass)],
    rules: &RuleIndex,
    typical: f32,
    gap_percent: f32,
    glyph_size: Option<f32>,
    art_size: Option<f32>,
) -> Vec<Fragment> {
    let gap = typical * gap_percent / 100.0;
    let bucket = (typical * 2.0).max(8.0);
    let mut slab: Vec<Fragment> = Vec::new();
    let mut alive: Vec<bool> = Vec::new();
    let mut buckets: BTreeMap<i32, Vec<u32>> = BTreeMap::new();
    let mut matches: Vec<(u32, f32)> = Vec::new();
    for index in sorted_by_left(items) {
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
                    glyph_size.is_some_and(|em| is_compact(&fragment.frame_box, &item, em));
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
                if ((ratio >= MIN_OVERLAP && !stacked) || compact) && !blocked {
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

#[derive(Clone, Copy, Debug)]
struct Block {
    x0: f32,
    x1: f32,
    count: u32,
}

impl Block {
    fn width(&self) -> f32 {
        self.x1 - self.x0
    }

    fn absorb(&mut self, other: &Block) {
        self.x0 = self.x0.min(other.x0);
        self.x1 = self.x1.max(other.x1);
        self.count += other.count;
    }
}

fn blocks_of(members: &[usize], fragments: &[Fragment], column_gap: f32) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    for &index in members {
        let b = &fragments[index].frame_box;
        let next = Block {
            x0: b.x0,
            x1: b.x1,
            count: 1,
        };
        match blocks.last_mut() {
            Some(last) if next.x0 - last.x1 < column_gap => last.absorb(&next),
            _ => blocks.push(next),
        }
    }
    blocks
}

fn merge_blocks(first: &[Block], second: &[Block], column_gap: f32) -> Vec<Block> {
    let mut all: Vec<Block> = first.iter().chain(second).copied().collect();
    all.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let mut blocks: Vec<Block> = Vec::with_capacity(all.len());
    for next in all {
        match blocks.last_mut() {
            Some(last) if next.x0 - last.x1 < column_gap => last.absorb(&next),
            _ => blocks.push(next),
        }
    }
    blocks
}

fn column_blocks(blocks: &[Block], rules: &RuleIndex, top: f32, bottom: f32) -> Option<Vec<Block>> {
    let mut columns: Vec<Block> = Vec::with_capacity(blocks.len());
    for next in blocks {
        work::add(1);
        match columns.last_mut() {
            Some(last) if rules.horizontal_across(last.x1, next.x0, top, bottom) => {
                last.absorb(next);
            }
            _ => columns.push(*next),
        }
    }
    let text_like = columns.iter().all(|block| block.count >= 2)
        && columns.windows(2).all(|pair| {
            pair[1].x0 - pair[0].x1 <= pair[0].width().min(pair[1].width()) * GUTTER_PERCENT / 100.0
        });
    (columns.len() > 1 && text_like).then_some(columns)
}

fn sorted_by_x(members: &mut [usize], fragments: &[Fragment]) {
    members.sort_by(|&a, &b| {
        let (a, b) = (&fragments[a].frame_box, &fragments[b].frame_box);
        a.x0.total_cmp(&b.x0).then(a.y0.total_cmp(&b.y0))
    });
}

fn sorted_by_y(members: &mut [usize], fragments: &[Fragment]) {
    members.sort_by(|&a, &b| {
        let (a, b) = (&fragments[a].frame_box, &fragments[b].frame_box);
        a.y0.total_cmp(&b.y0).then(a.x0.total_cmp(&b.x0))
    });
}

fn extent_of(members: &[usize], fragments: &[Fragment]) -> (f32, f32) {
    members
        .iter()
        .fold((f32::MAX, f32::MIN), |(top, bottom), &i| {
            let b = &fragments[i].frame_box;
            (top.min(b.y0), bottom.max(b.y1))
        })
}

fn into_columns(members: Vec<usize>, columns: &[Block], fragments: &[Fragment]) -> Vec<Vec<usize>> {
    let mut parts: Vec<Vec<usize>> = vec![Vec::new(); columns.len()];
    let mut current = 0;
    for index in members {
        while current + 1 < columns.len()
            && fragments[index].frame_box.x0 >= columns[current + 1].x0
        {
            current += 1;
        }
        parts[current].push(index);
    }
    parts
}

fn reading_order(fragments: &[Fragment], rules: &RuleIndex, typical: f32) -> Vec<usize> {
    let column_gap = typical * COLUMN_GAP_PERCENT / 100.0;
    let band_tolerance = typical * BAND_TOLERANCE_PERCENT / 100.0;
    let mut result = Vec::with_capacity(fragments.len());
    let mut stack: Vec<(u32, Vec<usize>)> = vec![(0, (0..fragments.len()).collect())];
    while let Some((depth, mut members)) = stack.pop() {
        work::add(members.len() as u64);
        if members.len() <= 1 {
            result.extend(members);
            continue;
        }
        if depth >= MAX_CUT_DEPTH {
            sorted_by_y(&mut members, fragments);
            result.extend(members);
            continue;
        }
        let (top, bottom) = extent_of(&members, fragments);
        sorted_by_x(&mut members, fragments);
        let blocks = blocks_of(&members, fragments, column_gap);
        if let Some(columns) = column_blocks(&blocks, rules, top, bottom) {
            let parts = into_columns(members, &columns, fragments);
            stack.extend(parts.into_iter().rev().map(|part| (depth + 1, part)));
            continue;
        }
        sorted_by_y(&mut members, fragments);
        let bands = split_runs(
            &members,
            fragments,
            |f| f.frame_box.y0,
            |f| f.frame_box.y1,
            |reach, next, _| next >= reach - band_tolerance,
        );
        if bands.len() == 1 {
            sorted_by_x(&mut members, fragments);
            result.extend(members);
            continue;
        }
        let mut sections: Vec<Vec<usize>> = Vec::new();
        let mut section: Vec<usize> = Vec::new();
        let mut section_blocks: Vec<Block> = Vec::new();
        let (mut section_top, mut section_bottom) = (f32::MAX, f32::MIN);
        for mut band in bands {
            work::add(band.len() as u64);
            let (band_top, band_bottom) = extent_of(&band, fragments);
            sorted_by_x(&mut band, fragments);
            let band_blocks = blocks_of(&band, fragments, column_gap);
            let merged = merge_blocks(&section_blocks, &band_blocks, column_gap);
            let joins = !section.is_empty()
                && column_blocks(
                    &merged,
                    rules,
                    section_top.min(band_top),
                    section_bottom.max(band_bottom),
                )
                .is_some();
            if !joins && !section.is_empty() {
                sections.push(std::mem::take(&mut section));
                section_blocks.clear();
                (section_top, section_bottom) = (f32::MAX, f32::MIN);
            }
            section_blocks = if joins { merged } else { band_blocks };
            section_top = section_top.min(band_top);
            section_bottom = section_bottom.max(band_bottom);
            section.extend(band);
        }
        sections.push(section);
        if sections.len() == 1 {
            sorted_by_y(&mut members, fragments);
            result.extend(members);
            continue;
        }
        stack.extend(sections.into_iter().rev().map(|part| (depth + 1, part)));
    }
    result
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

type Key = fn(&FloatBox) -> (f32, f32);

fn clusters(
    items: &mut [(usize, f32, f32)],
    along: impl Fn(&(usize, f32, f32)) -> f32,
    tolerance: impl Fn(f32) -> f32,
) -> Vec<std::ops::Range<usize>> {
    items.sort_by(|a, b| along(a).total_cmp(&along(b)));
    work::add(items.len() as u64);
    let mut found = Vec::new();
    let mut start = 0;
    for at in 1..=items.len() {
        if at == items.len()
            || along(&items[at]) - along(&items[start]) > tolerance(along(&items[start]))
        {
            found.push(start..at);
            start = at;
        }
    }
    found
}

fn series_members(items: &mut [(usize, f32, f32)], edge_tolerance: f32, found: &mut [bool]) {
    for edge_cluster in clusters(items, |item| item.1, |_| edge_tolerance) {
        let group = &mut items[edge_cluster];
        for size_cluster in clusters(
            group,
            |item| item.2,
            |size| (size * SERIES_SIZE_PERCENT / 100.0).max(1.0),
        ) {
            if size_cluster.len() >= SERIES_MIN {
                for item in &group[size_cluster] {
                    found[item.0] = true;
                }
            }
        }
    }
}

fn bar_series(groups: &[Fragment], typical: f32) -> Vec<bool> {
    let edge_tolerance = (typical * SERIES_EDGE_PERCENT / 100.0).max(2.0);
    let strokes: Vec<usize> = (0..groups.len())
        .filter(|&at| groups[at].mass.is_solid_stroke())
        .collect();
    let mut found = vec![false; groups.len()];
    let keys: [Key; 8] = [
        |b| (b.y1, b.x1 - b.x0),
        |b| (b.y0, b.x1 - b.x0),
        |b| (b.x0, b.height()),
        |b| (b.x1, b.height()),
        |b| (b.x0, b.x1 - b.x0),
        |b| (b.x1, b.x1 - b.x0),
        |b| (b.y0, b.height()),
        |b| (b.y1, b.height()),
    ];
    for key in keys {
        let mut items: Vec<(usize, f32, f32)> = strokes
            .iter()
            .map(|&at| {
                let (edge, size) = key(&groups[at].frame_box);
                (at, edge, size)
            })
            .collect();
        series_members(&mut items, edge_tolerance, &mut found);
    }
    found
}

fn text_groups(groups: Vec<Fragment>, drawing: &[FloatBox], typical: f32) -> Vec<Fragment> {
    let cell_size = typical * NEIGHBOUR_REACH_PERCENT / 100.0;
    let cell = |b: &FloatBox| {
        (
            ((b.x0 + b.x1) / 2.0 / cell_size).floor() as i32,
            ((b.y0 + b.y1) / 2.0 / cell_size).floor() as i32,
        )
    };
    let mut tally: BTreeMap<(i32, i32), Neighbours> = BTreeMap::new();
    for group in &groups {
        work::add(1);
        let entry = tally.entry(cell(&group.frame_box)).or_default();
        if group.mass.letters > 0 {
            entry.glyphs += 1;
        } else if !group.mass.reads_as_glyphs() {
            entry.junk += 1;
        }
    }
    for b in drawing {
        work::add(1);
        tally.entry(cell(b)).or_default().junk += 1;
    }
    let series = bar_series(&groups, typical);
    groups
        .into_iter()
        .enumerate()
        .filter(|(at, group)| {
            work::add(1);
            if group.mass.letters > 0 {
                return true;
            }
            let tall = group.frame_box.height() >= typical * MIN_LINE_HEIGHT_PERCENT / 100.0;
            if !group.mass.reads_as_glyphs() || !tall || series[*at] {
                return false;
            }
            let (cx, cy) = cell(&group.frame_box);
            let mut around = Neighbours::default();
            for x in cx - 1..=cx + 1 {
                for y in cy - 1..=cy + 1 {
                    if let Some(found) = tally.get(&(x, y)) {
                        around.glyphs += found.glyphs;
                        around.junk += found.junk;
                    }
                }
            }
            around.junk <= around.glyphs + 1
        })
        .map(|(_, group)| group)
        .collect()
}

/// Groups the text components into lines and orders them for reading.
///
/// Component boxes are turned into the deskewed frame mathematically, never as pixels. Left to
/// right, a component joins the open line it overlaps vertically by half unless a gap wider than
/// about a character, or a rule across the gap, separates them, which also keeps syllables that
/// broke into several components in one line. The lines are ordered by a recursive cut in the
/// manner of Nagy and Seth: columns first, where a white gap crosses no horizontal rule, then
/// bands from top to bottom.
pub(crate) fn build_lines(
    text: &[Component],
    drawing: &[Component],
    rules: &[Rule],
    frame: Frame,
    scale: Scale,
) -> Vec<Line> {
    if text.is_empty() {
        return Vec::new();
    }
    let items = frame_boxes(text, frame);
    let piece = median(text.iter().map(Component::height)).max(scale.pixels(8)) as f32;
    let index = RuleIndex::new(rules);
    let pieces: Vec<(FloatBox, Mass)> = group(&items, &index, piece, PIECE_GAP_PERCENT, None, None)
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
    let fragments = text_groups(fragments, &drawing_boxes, typical);
    reading_order(&fragments, &index, typical)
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
