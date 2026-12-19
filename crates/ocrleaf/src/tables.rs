use crate::shapes::FloatBox;
use crate::work;

const MIN_RULE_OVERLAP: f32 = 0.5;
const MIN_COLUMN_GAP_HEIGHTS: f32 = 1.0;
const MIN_COLUMN_RULE_SHARE: f32 = 0.5;
const MIN_UNRULED_ROWS: usize = 3;

/// A line of text in the deskewed frame, with the box of each of its words.
pub(crate) struct Placed<'a> {
    pub(crate) bounds: FloatBox,
    pub(crate) words: Vec<(FloatBox, &'a str)>,
}

/// A rule in the deskewed frame: along the lines when `horizontal`, across them otherwise, at
/// `at` across its length and from `from` to `to` along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Segment {
    pub(crate) horizontal: bool,
    pub(crate) at: f32,
    pub(crate) from: f32,
    pub(crate) to: f32,
}

/// A table found among the lines: its box in the deskewed frame, the lines it holds by index,
/// and the text of its cells, row by row, with the same number of cells in every row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub(crate) bounds: FloatBox,
    pub(crate) lines: Vec<usize>,
    pub(crate) rows: Vec<Vec<String>>,
}

fn overlap(a: &Segment, b: &Segment) -> f32 {
    let shared = a.to.min(b.to) - a.from.max(b.from);
    shared / (a.to - a.from).min(b.to - b.from).max(1.0)
}

fn stacks(rules: &[Segment]) -> Vec<Vec<Segment>> {
    let mut across: Vec<Segment> = rules.iter().copied().filter(|r| r.horizontal).collect();
    across.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut stacks: Vec<Vec<Segment>> = Vec::new();
    for rule in across {
        work::add(stacks.len() as u64 + 1);
        match stacks.iter_mut().find(|stack| {
            stack
                .last()
                .is_some_and(|last| overlap(last, &rule) >= MIN_RULE_OVERLAP)
        }) {
            Some(stack) => stack.push(rule),
            None => stacks.push(vec![rule]),
        }
    }
    stacks.retain(|stack| stack.len() >= 2);
    stacks
}

fn center(bounds: &FloatBox) -> (f32, f32) {
    ((bounds.x0 + bounds.x1) / 2.0, (bounds.y0 + bounds.y1) / 2.0)
}

fn column_edges(
    region: &FloatBox,
    held: &[(usize, &Placed)],
    rules: &[Segment],
    height: f32,
) -> (Vec<f32>, bool) {
    let span = region.y1 - region.y0;
    let mut walls: Vec<f32> = rules
        .iter()
        .filter(|rule| {
            !rule.horizontal
                && rule.at > region.x0 + height
                && rule.at < region.x1 - height
                && rule.to.min(region.y1) - rule.from.max(region.y0) >= span * MIN_COLUMN_RULE_SHARE
        })
        .map(|rule| rule.at)
        .collect();
    if !walls.is_empty() {
        walls.sort_by(f32::total_cmp);
        walls.dedup_by(|a, b| *a - *b < height);
        return (walls, true);
    }
    let mut inked: Vec<(f32, f32)> = held
        .iter()
        .flat_map(|(_, line)| line.words.iter().map(|(bounds, _)| (bounds.x0, bounds.x1)))
        .collect();
    inked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut edges = Vec::new();
    let mut reach = f32::NEG_INFINITY;
    for (x0, x1) in inked {
        if reach > f32::NEG_INFINITY && x0 - reach >= height * MIN_COLUMN_GAP_HEIGHTS {
            edges.push((reach + x0) / 2.0);
        }
        reach = reach.max(x1);
    }
    (edges, false)
}

fn column_of(edges: &[f32], x: f32) -> usize {
    edges.iter().take_while(|&&edge| edge < x).count()
}

fn grid(held: &[(usize, &Placed)], edges: &[f32], bands: &[f32], walled: bool) -> Vec<Vec<String>> {
    let columns = edges.len() + 1;
    let mut fragments: Vec<(f32, usize, usize, String)> = Vec::new();
    for (_, line) in held {
        let mut parts: Vec<Vec<&str>> = vec![Vec::new(); columns];
        for (bounds, word) in &line.words {
            parts[column_of(edges, center(bounds).0)].push(word);
        }
        let y = center(&line.bounds).1;
        let band = column_of(bands, y);
        for (column, words) in parts.into_iter().enumerate() {
            if !words.is_empty() {
                fragments.push((line.bounds.y0, band, column, words.join(" ")));
            }
        }
    }
    fragments.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut band_of_row = usize::MAX;
    for (_, band, column, text) in fragments {
        let new_band = band != band_of_row;
        let new_row = new_band
            || (!walled
                && column == 0
                && rows
                    .last()
                    .is_some_and(|row| row.iter().any(|cell| !cell.is_empty())));
        if new_row {
            rows.push(vec![String::new(); columns]);
            band_of_row = band;
        }
        if let Some(cell) = rows.last_mut().map(|row| &mut row[column]) {
            if !cell.is_empty() {
                cell.push(' ');
            }
            cell.push_str(&text);
        }
    }
    rows
}

fn side_by_side(left: &FloatBox, right: &FloatBox) -> bool {
    let shared = left.y1.min(right.y1) - left.y0.max(right.y0);
    shared * 2.0 >= left.height().min(right.height()) && right.x0 >= left.x1
}

fn rows_of_cells(lines: &[Placed], taken: &[bool]) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let joins = !taken[at]
            && rows.last().is_some_and(|row| {
                let last = row[row.len() - 1];
                last + 1 == at && !taken[last] && side_by_side(&lines[last].bounds, &line.bounds)
            });
        match rows.last_mut() {
            Some(row) if joins => row.push(at),
            _ => rows.push(vec![at]),
        }
    }
    rows
}

fn read_row_by_row(lines: &[Placed], held: &[(usize, &Placed)]) -> bool {
    let sides = held
        .windows(2)
        .filter(|pair| {
            pair[0].0 + 1 == pair[1].0
                && side_by_side(&lines[pair[0].0].bounds, &lines[pair[1].0].bounds)
        })
        .count();
    sides >= 2 && sides * 4 >= held.len()
}

fn unruled(lines: &[Placed], taken: &[bool], height: f32) -> Vec<Found> {
    work::add(lines.len() as u64);
    let rows = rows_of_cells(lines, taken);
    let mut found = Vec::new();
    for run in rows.split(|row| row.len() < 2) {
        if run.len() < MIN_UNRULED_ROWS {
            continue;
        }
        let held: Vec<(usize, &Placed)> =
            run.iter().flatten().map(|&at| (at, &lines[at])).collect();
        let bounds = held[1..]
            .iter()
            .fold(held[0].1.bounds, |acc, (_, line)| acc.union(&line.bounds));
        let (edges, _) = column_edges(&bounds, &held, &[], height);
        let widest = run.iter().map(Vec::len).max().unwrap_or(0);
        if edges.len() + 1 != widest {
            continue;
        }
        let distinct = run.iter().all(|row| {
            let mut columns: Vec<usize> = row
                .iter()
                .map(|&at| column_of(&edges, center(&lines[at].bounds).0))
                .collect();
            let count = columns.len();
            columns.dedup();
            columns.len() == count
        });
        if !distinct {
            continue;
        }
        let rows = run
            .iter()
            .map(|row| {
                let mut cells = vec![String::new(); widest];
                for &at in row {
                    let words: Vec<&str> = lines[at].words.iter().map(|(_, word)| *word).collect();
                    cells[column_of(&edges, center(&lines[at].bounds).0)] = words.join(" ");
                }
                cells
            })
            .collect();
        found.push(Found {
            bounds,
            lines: held.iter().map(|(at, _)| *at).collect(),
            rows,
        });
    }
    found
}

/// Finds the tables among the lines of a page. A ruled table is a stack of at least two rules
/// along the lines, where the text between them falls into at least two columns and two rows.
/// Its columns are cut at the rules across the lines when it has them and at the white gaps that
/// no word of the table crosses otherwise, and its rows at the rules along the lines and, inside
/// a table without rules across them, where a line starts again in the first column. A table
/// without rules is a run of at least three rows of cells, each row lines that follow one
/// another in reading order side by side, whose cells fall into the same white-gap columns.
pub(crate) fn find_tables(lines: &[Placed], rules: &[Segment], height: f32) -> Vec<Found> {
    let mut found = Vec::new();
    for stack in stacks(rules) {
        let region = FloatBox {
            x0: stack
                .iter()
                .map(|rule| rule.from)
                .fold(f32::INFINITY, f32::min),
            y0: stack[0].at,
            x1: stack
                .iter()
                .map(|rule| rule.to)
                .fold(f32::NEG_INFINITY, f32::max),
            y1: stack[stack.len() - 1].at,
        };
        work::add(lines.len() as u64);
        let held: Vec<(usize, &Placed)> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                let (x, y) = center(&line.bounds);
                x > region.x0 && x < region.x1 && y > region.y0 && y < region.y1
            })
            .collect();
        let (edges, walled) = column_edges(&region, &held, rules, height);
        if edges.is_empty() || (!walled && !read_row_by_row(lines, &held)) {
            continue;
        }
        let bands: Vec<f32> = stack[1..stack.len() - 1]
            .iter()
            .map(|rule| rule.at)
            .collect();
        let rows = grid(&held, &edges, &bands, walled);
        if rows.len() < 2 {
            continue;
        }
        found.push(Found {
            bounds: region,
            lines: held.iter().map(|(at, _)| *at).collect(),
            rows,
        });
    }
    let mut taken = vec![false; lines.len()];
    for table in &found {
        for &at in &table.lines {
            taken[at] = true;
        }
    }
    found.extend(unruled(lines, &taken, height));
    found.sort_by_key(|table| table.lines.first().copied());
    found
}

#[cfg(test)]
#[path = "tables.test.rs"]
mod tests;
