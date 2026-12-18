use crate::lines::Fragment;
use crate::lines::RuleIndex;
use crate::lines::split_runs;
use crate::work;

const COLUMN_GAP_PERCENT: f32 = 200.0;
const BAND_TOLERANCE_PERCENT: f32 = 20.0;
const MAX_CUT_DEPTH: u32 = 32;
const GUTTER_PERCENT: f32 = 50.0;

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

pub(super) fn reading_order(fragments: &[Fragment], rules: &RuleIndex, typical: f32) -> Vec<usize> {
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
