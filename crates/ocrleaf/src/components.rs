use crate::bitmap::BitPage;
use crate::error::StageError;
use crate::work;

/// The most components, counted as run labels, that one page may produce.
pub(crate) const MAX_COMPONENTS: usize = 200_000;

/// One 8-connected group of ink pixels, kept as its box and pixel count only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Component {
    pub(crate) x0: u32,
    pub(crate) y0: u32,
    pub(crate) x1: u32,
    pub(crate) y1: u32,
    pub(crate) pixels: u32,
}

impl Component {
    pub(crate) fn width(&self) -> u32 {
        self.x1 - self.x0
    }

    pub(crate) fn height(&self) -> u32 {
        self.y1 - self.y0
    }
}

#[derive(Clone, Copy, Debug)]
struct Run {
    x0: u32,
    x1: u32,
    label: u32,
}

fn next_set(words: &[u64], from: usize) -> Option<usize> {
    let mut index = from / 64;
    let mut word = *words.get(index)? & (!0u64 << (from % 64));
    while word == 0 {
        index += 1;
        word = *words.get(index)?;
    }
    Some(index * 64 + word.trailing_zeros() as usize)
}

fn next_clear(words: &[u64], from: usize, width: usize) -> usize {
    let mut index = from / 64;
    let mut word = !words[index] & (!0u64 << (from % 64));
    while word == 0 {
        index += 1;
        match words.get(index) {
            Some(&next) => word = !next,
            None => return width,
        }
    }
    (index * 64 + word.trailing_zeros() as usize).min(width)
}

fn runs_of_row(words: &[u64], width: usize, out: &mut Vec<Run>) {
    out.clear();
    let mut x = 0;
    while x < width {
        let Some(start) = next_set(words, x) else {
            break;
        };
        let end = next_clear(words, start, width);
        out.push(Run {
            x0: start as u32,
            x1: end as u32,
            label: 0,
        });
        x = end;
    }
}

fn find(parent: &mut [u32], mut label: u32) -> u32 {
    while parent[label as usize] != label {
        let grandparent = parent[parent[label as usize] as usize];
        parent[label as usize] = grandparent;
        label = grandparent;
    }
    label
}

/// Finds the 8-connected components of the ink in one pass over the rows, merging the runs of a
/// row with the runs of the row above through a union-find over run labels. It returns an error
/// as soon as more than `limit` labels are needed.
pub(crate) fn extract(bits: &BitPage, limit: usize) -> Result<Vec<Component>, StageError> {
    let mut parent: Vec<u32> = Vec::new();
    let mut stats: Vec<Component> = Vec::new();
    let mut previous: Vec<Run> = Vec::new();
    let mut current: Vec<Run> = Vec::new();
    for y in 0..bits.rows() {
        work::add(bits.words_per_row() as u64);
        runs_of_row(bits.row(y), bits.width, &mut current);
        let mut cursor = 0usize;
        for run in &mut current {
            work::add(1);
            while cursor < previous.len() && previous[cursor].x1 < run.x0 {
                cursor += 1;
            }
            let mut scan = cursor;
            let mut root: Option<u32> = None;
            while scan < previous.len() && previous[scan].x0 <= run.x1 {
                let other = find(&mut parent, previous[scan].label);
                root = Some(match root {
                    None => other,
                    Some(kept) if kept == other => kept,
                    Some(kept) => {
                        work::add(1);
                        let (low, high) = (kept.min(other), kept.max(other));
                        parent[high as usize] = low;
                        let absorbed = stats[high as usize];
                        let target = &mut stats[low as usize];
                        target.x0 = target.x0.min(absorbed.x0);
                        target.y0 = target.y0.min(absorbed.y0);
                        target.x1 = target.x1.max(absorbed.x1);
                        target.y1 = target.y1.max(absorbed.y1);
                        target.pixels += absorbed.pixels;
                        low
                    }
                });
                scan += 1;
            }
            cursor = scan.saturating_sub(1).max(cursor);
            let label = match root {
                Some(label) => label,
                None => {
                    if parent.len() >= limit {
                        return Err(StageError::LimitExceeded);
                    }
                    let label = parent.len() as u32;
                    parent.push(label);
                    stats.push(Component {
                        x0: run.x0,
                        y0: y as u32,
                        x1: run.x1,
                        y1: y as u32 + 1,
                        pixels: 0,
                    });
                    label
                }
            };
            let target = &mut stats[label as usize];
            target.x0 = target.x0.min(run.x0);
            target.x1 = target.x1.max(run.x1);
            target.y1 = y as u32 + 1;
            target.pixels += run.x1 - run.x0;
            run.label = label;
        }
        std::mem::swap(&mut previous, &mut current);
    }
    work::add(parent.len() as u64);
    Ok(stats
        .into_iter()
        .enumerate()
        .filter(|&(label, _)| parent[label] == label as u32)
        .map(|(_, component)| component)
        .collect())
}

#[cfg(test)]
#[path = "components.test.rs"]
mod tests;
