use crate::rect::Rect;

const MATCH_IOU: f32 = 0.5;

fn without_whitespace(text: &str) -> Vec<char> {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, &left) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, &right) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(left != right);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Character error rate: the edit distance between the texts over the reference length.
///
/// Both texts lose all whitespace first and are compared by Unicode scalar value, with no
/// Unicode normalization, so a full-width letter and its ASCII form count as different. An empty
/// reference scores zero when the hypothesis is empty too, and one otherwise. The rate can pass one.
pub fn char_error_rate(reference: &str, hypothesis: &str) -> f64 {
    let reference = without_whitespace(reference);
    let hypothesis = without_whitespace(hypothesis);
    if reference.is_empty() {
        return if hypothesis.is_empty() { 0.0 } else { 1.0 };
    }
    edit_distance(&reference, &hypothesis) as f64 / reference.len() as f64
}

/// One step of the edit script that turns a reference into a hypothesis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditOp {
    Keep(char),
    Replace(char, char),
    Drop(char),
    Add(char),
}

/// The edit script of minimal cost between two texts with their whitespace removed, in reference
/// order. Its cost is the numerator of `char_error_rate`. Memory grows with the product of the
/// lengths, so it is meant for diagnostics on a page of text, not for a scorer in a loop.
pub fn align(reference: &str, hypothesis: &str) -> Vec<EditOp> {
    let a = without_whitespace(reference);
    let b = without_whitespace(hypothesis);
    let width = b.len() + 1;
    let mut cost = vec![0u32; (a.len() + 1) * width];
    for (j, slot) in cost.iter_mut().enumerate().take(width) {
        *slot = j as u32;
    }
    for i in 1..=a.len() {
        cost[i * width] = i as u32;
        for j in 1..=b.len() {
            let diagonal = cost[(i - 1) * width + j - 1] + u32::from(a[i - 1] != b[j - 1]);
            let up = cost[(i - 1) * width + j] + 1;
            let left = cost[i * width + j - 1] + 1;
            cost[i * width + j] = diagonal.min(up).min(left);
        }
    }
    let (mut i, mut j) = (a.len(), b.len());
    let mut ops = Vec::new();
    while i > 0 || j > 0 {
        let here = cost[i * width + j];
        if i > 0 && j > 0 && here == cost[(i - 1) * width + j - 1] + u32::from(a[i - 1] != b[j - 1])
        {
            ops.push(if a[i - 1] == b[j - 1] {
                EditOp::Keep(a[i - 1])
            } else {
                EditOp::Replace(a[i - 1], b[j - 1])
            });
            i -= 1;
            j -= 1;
        } else if i > 0 && here == cost[(i - 1) * width + j] + 1 {
            ops.push(EditOp::Drop(a[i - 1]));
            i -= 1;
        } else {
            ops.push(EditOp::Add(b[j - 1]));
            j -= 1;
        }
    }
    ops.reverse();
    ops
}

/// Word accuracy: the share of reference words found in order in the hypothesis, as the longest
/// common subsequence of the whitespace-separated words over the reference word count. A text
/// with no words scores one.
pub fn word_accuracy(reference: &str, hypothesis: &str) -> f64 {
    let reference: Vec<&str> = reference.split_whitespace().collect();
    let hypothesis: Vec<&str> = hypothesis.split_whitespace().collect();
    if reference.is_empty() {
        return 1.0;
    }
    let mut previous = vec![0usize; hypothesis.len() + 1];
    let mut current = vec![0usize; hypothesis.len() + 1];
    for &word in &reference {
        for (j, &other) in hypothesis.iter().enumerate() {
            current[j + 1] = if word == other {
                previous[j] + 1
            } else {
                previous[j + 1].max(current[j])
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[hypothesis.len()] as f64 / reference.len() as f64
}

/// Line box recall: the share of truth boxes matched one to one with a predicted box whose
/// intersection over union is at least one half. Pairs are taken by descending overlap, so a
/// predicted box that merges two lines counts for at most one of them. No truth boxes scores one.
pub fn line_recall(truth: &[Rect], predicted: &[Rect]) -> f64 {
    if truth.is_empty() {
        return 1.0;
    }
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (line_index, line) in truth.iter().enumerate() {
        for (guess_index, guess) in predicted.iter().enumerate() {
            let overlap = line.iou(guess);
            if overlap >= MATCH_IOU {
                pairs.push((overlap, line_index, guess_index));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut line_taken = vec![false; truth.len()];
    let mut guess_taken = vec![false; predicted.len()];
    let mut found = 0;
    for (_, line_index, guess_index) in pairs {
        if !line_taken[line_index] && !guess_taken[guess_index] {
            line_taken[line_index] = true;
            guess_taken[guess_index] = true;
            found += 1;
        }
    }
    found as f64 / truth.len() as f64
}

/// The absolute difference between two skew angles in degrees, where a half turn is no
/// difference, so the result lies in 0 to 90.
pub fn skew_error(truth_degrees: f32, predicted_degrees: f32) -> f32 {
    ((truth_degrees - predicted_degrees + 90.0).rem_euclid(180.0) - 90.0).abs()
}

#[cfg(test)]
#[path = "score.test.rs"]
mod tests;
