use std::collections::BTreeMap;

use crate::lines::Fragment;
use crate::lines::MIN_LINE_HEIGHT_PERCENT;
use crate::shapes::FloatBox;
use crate::work;

const NEIGHBOUR_REACH_PERCENT: f32 = 700.0;
const SERIES_MIN: usize = 3;
const SERIES_EDGE_PERCENT: f32 = 10.0;
const SERIES_SIZE_PERCENT: f32 = 25.0;

#[derive(Clone, Copy, Debug, Default)]
struct Neighbours {
    glyphs: i64,
    junk: i64,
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

pub(super) fn text_groups(
    groups: Vec<Fragment>,
    drawing: &[FloatBox],
    typical: f32,
) -> Vec<Fragment> {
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
