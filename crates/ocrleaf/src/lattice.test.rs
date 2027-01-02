use super::*;
use crate::testkit::bits_from;
use crate::testkit::scale_300;
use crate::work;

fn read(blobs: &[(usize, usize, usize, usize)], width: usize) -> Segmented {
    let page = bits_from(width, 60, |x, y| {
        blobs
            .iter()
            .any(|&(x0, y0, x1, y1)| (x0..x1).contains(&x) && (y0..y1).contains(&y))
    });
    let line = FloatBox {
        x0: 0.0,
        y0: 10.0,
        x1: width as f32,
        y1: 42.0,
    };
    segment(&page, Frame::new(0), &line, scale_300(width, 60))
}

#[test]
fn separate_blobs_are_separate_primitives_with_their_own_rows() {
    let found = read(&[(10, 12, 24, 40), (30, 20, 44, 40)], 80);
    assert_eq!(found.height, 32);
    assert_eq!(
        found.primitives,
        vec![
            Primitive {
                x0: 10,
                x1: 24,
                y0: 12,
                y1: 40,
                forced: false,
            },
            Primitive {
                x0: 30,
                x1: 44,
                y0: 20,
                y1: 40,
                forced: false,
            },
        ]
    );
}

#[test]
fn pieces_that_overlap_horizontally_are_one_primitive() {
    let found = read(&[(20, 24, 23, 40), (20, 12, 23, 16)], 60);
    assert_eq!(found.primitives.len(), 1);
    assert_eq!(found.primitives[0].y0, 12);
    assert_eq!(found.primitives[0].y1, 40);
}

#[test]
fn a_speck_is_dropped() {
    let found = read(&[(10, 20, 11, 22), (30, 12, 44, 40)], 60);
    assert_eq!(found.primitives.len(), 1);
    assert_eq!(found.primitives[0].x0, 30);
}

#[test]
fn two_touching_squares_are_cut_at_their_bridge() {
    let found = read(&[(10, 12, 40, 40), (40, 24, 42, 28), (42, 12, 72, 40)], 90);
    assert_eq!(found.primitives.len(), 2);
    assert!((38..=44).contains(&found.primitives[0].x1));
    assert!((38..=44).contains(&found.primitives[1].x0));
}

#[test]
fn a_solid_bar_wider_than_any_character_is_cut_into_pieces_no_wider_than_one() {
    let found = read(&[(10, 30, 70, 34)], 90);
    assert!(found.primitives.len() > 1);
    assert!(found.primitives.iter().all(|p| p.x1 - p.x0 <= 41));
    assert_eq!(found.primitives[0].x0, 10);
    assert_eq!(found.primitives.last().unwrap().x1, 70);
    assert!(found.primitives[1..].iter().all(|p| p.forced));
}

#[test]
fn a_line_of_narrow_letters_cuts_a_run_that_holds_two_of_them() {
    let mut boxes: Vec<(usize, usize, usize, usize)> = (0..9)
        .map(|n| (10 + 20 * n, 8, 10 + 20 * n + 9, 40))
        .collect();
    boxes.push((200, 8, 224, 40));
    let found = read(&boxes, 260);
    assert_eq!(found.primitives.len(), 11);
    assert!(found.primitives[10].forced);
    assert!(!found.primitives[9].forced);
}

#[test]
fn natural_edges_do_not_read_a_forced_piece_alone() {
    let mut found = primitives(&[(0, 10), (10, 20), (30, 40)]);
    found.primitives[1].forced = true;
    let spans: Vec<(u32, u32, i32)> = natural_edges(&found)
        .iter()
        .map(|e| (e.from, e.to, e.x1))
        .collect();
    assert_eq!(spans, vec![(0, 2, 20), (2, 3, 40)]);
    assert_eq!(edges(&found, false), natural_edges(&found));
}

fn primitives(spans: &[(i32, i32)]) -> Segmented {
    Segmented {
        height: 32,
        primitives: spans
            .iter()
            .map(|&(x0, x1)| Primitive {
                x0,
                x1,
                y0: 0,
                y1: 32,
                forced: false,
            })
            .collect(),
    }
}

#[test]
fn edges_join_runs_of_near_primitives() {
    let found = edges(&primitives(&[(0, 10), (12, 22), (24, 34)]), true);
    let spans: Vec<(u32, u32)> = found.iter().map(|e| (e.from, e.to)).collect();
    assert_eq!(spans, vec![(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]);
    assert_eq!(found[1].gap_squared, 4);
    assert_eq!(found[2].gap_squared, 8);
}

#[test]
fn edges_do_not_cross_a_wide_gap_or_grow_wider_than_a_character() {
    let found = edges(&primitives(&[(0, 10), (30, 40)]), true);
    assert_eq!(found.len(), 2);
    let found = edges(&primitives(&[(0, 18), (20, 38), (40, 58)]), true);
    let spans: Vec<(u32, u32)> = found.iter().map(|e| (e.from, e.to)).collect();
    assert_eq!(spans, vec![(0, 1), (0, 2), (1, 2), (1, 3), (2, 3)]);
}

#[test]
fn edges_without_joins_are_the_primitives_alone() {
    let found = edges(&primitives(&[(0, 10), (12, 22)]), false);
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|e| e.to == e.from + 1));
}

#[test]
fn no_edge_spans_more_than_the_limit() {
    let spans: Vec<(i32, i32)> = (0..12).map(|i| (i * 3, i * 3 + 2)).collect();
    let found = edges(&primitives(&spans), true);
    assert!(found.iter().all(|e| (e.to - e.from) as usize <= MAX_SPAN));
}

#[test]
fn a_line_of_noise_keeps_every_primitive() {
    let page = bits_from(8000, 60, |x, _| x % 4 < 2);
    let line = FloatBox {
        x0: 0.0,
        y0: 10.0,
        x1: 8000.0,
        y1: 42.0,
    };
    let found = segment(&page, Frame::new(0), &line, scale_300(8000, 60));
    assert_eq!(found.primitives.len(), 2000);
}

fn comb_work(width: usize) -> (u64, usize) {
    let page = bits_from(width, 60, |x, y| {
        let phase = x % 6;
        let depth = 17 - 16 * x / width;
        let rows = if phase < 4 { 30 } else { depth };
        (10..10 + rows).contains(&y)
    });
    let line = FloatBox {
        x0: 0.0,
        y0: 10.0,
        x1: width as f32,
        y1: 42.0,
    };
    work::take();
    let found = segment(&page, Frame::new(0), &line, scale_300(width, 60));
    (work::take(), found.primitives.len())
}

#[test]
fn the_work_of_cutting_a_comb_grows_linearly_with_its_width() {
    let (small, small_cuts) = comb_work(1200);
    let (large, large_cuts) = comb_work(4800);
    println!(
        "comb N {small} 4N {large} ratio {:.2} pieces {small_cuts} {large_cuts}",
        large as f64 / small as f64
    );
    assert!(small_cuts > 100, "the comb was not cut: {small_cuts}");
    assert!(large_cuts >= 3 * small_cuts);
    assert!(large <= 5 * small, "{large} against {small}");
}

#[test]
fn the_edge_count_is_the_length_of_the_edges_without_counting_work() {
    let found = primitives(&[(0, 6), (8, 14), (16, 22), (24, 30), (60, 66)]);
    for joins in [true, false] {
        work::take();
        let counted = count_edges(&found, joins);
        assert_eq!(work::take(), 0);
        let built = edges(&found, joins);
        assert_eq!(counted, built.len());
        assert_eq!(built.capacity(), built.len());
    }
}

#[test]
fn a_dense_line_stays_within_the_parts_the_charge_allows() {
    let width = 200;
    let page = bits_from(width, 60, |x, y| x % 3 < 2 && (20..40).contains(&y));
    let line = FloatBox {
        x0: 0.0,
        y0: 10.0,
        x1: width as f32,
        y1: 50.0,
    };
    let found = segment(&page, Frame::new(0), &line, scale_300(width, 60));
    assert!(found.primitives.len() > 10);
    assert!(found.primitives.capacity() <= max_parts(width + 2));
    assert!(segment_bytes(width + 2) >= found.primitives.capacity() * size_of::<Primitive>());
}

fn slanted_pair(gap: usize, left_end: usize) -> Segmented {
    let width = 70;
    let page = bits_from(width, 60, |x, y| {
        if !(12..40).contains(&y) {
            return false;
        }
        let edge = left_end + (y - 12) / 4;
        (10..edge).contains(&x) || (edge + gap..50).contains(&x)
    });
    let line = FloatBox {
        x0: 0.0,
        y0: 10.0,
        x1: width as f32,
        y1: 42.0,
    };
    segment(&page, Frame::new(0), &line, scale_300(width, 60))
}

#[test]
fn a_kerned_pair_whose_slants_share_columns_is_cut_between_its_letters() {
    let found = slanted_pair(2, 24);
    let spans: Vec<(i32, i32)> = found.primitives.iter().map(|p| (p.x0, p.x1)).collect();
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert!((26..=31).contains(&spans[0].1), "{spans:?}");
    assert_eq!(spans[1].0, spans[0].1);
    assert!(found.primitives[1].forced);
    assert_eq!(natural_edges(&found).len(), 1);
}

#[test]
fn pieces_that_share_more_columns_than_a_kerned_pair_stay_one_run() {
    let found = slanted_pair(2, 14);
    let spans: Vec<(i32, i32)> = found.primitives.iter().map(|p| (p.x0, p.x1)).collect();
    assert_eq!(spans, vec![(10, 50)]);
}

#[test]
fn labeling_the_widest_run_of_specks_keeps_every_work_area_within_its_charge() {
    let width = LABEL_WIDTH;
    let rows = LABEL_ROWS;
    let page = bits_from(width, rows, |x, y| (x + y) % 2 == 0);
    let mut labeler = Labeler::new();
    let capacities = |labeler: &Labeler| {
        [
            labeler.parent.capacity(),
            labeler.boxes.capacity(),
            labeler.previous.capacity(),
            labeler.current.capacity(),
            labeler.tall.capacity(),
            labeler.cuts.capacity(),
        ]
    };
    let before = capacities(&labeler);
    let bounds = (0, 0, width as i32, rows as i32);
    kerned_cuts(
        &page,
        Frame::new(0),
        bounds,
        (0, width),
        rows as i32,
        &mut labeler,
    );
    assert_eq!(capacities(&labeler), before);
    assert!(!labeler.parent.is_empty());
    assert!(segment_bytes(0) >= Labeler::BYTES);
}

#[test]
fn a_thin_stroke_that_joins_two_letters_stays_with_the_letter_on_its_left() {
    let found = read(&[(10, 18, 14, 42), (14, 18, 22, 21), (22, 18, 36, 42)], 60);
    assert_eq!(found.primitives.len(), 2);
    assert_eq!(found.primitives[0].x0, 10);
    assert_eq!(found.primitives[0].x1, 21);
    assert_eq!(found.primitives[1].x0, 21);
}

#[test]
fn an_underscore_whose_ends_lie_under_its_neighbours_is_a_part_of_its_own() {
    let found = read(
        &[
            (10, 12, 30, 36),
            (27, 39, 45, 41),
            (42, 12, 62, 15),
            (50, 15, 54, 36),
        ],
        80,
    );
    let parts: Vec<(i32, i32)> = found.primitives.iter().map(|p| (p.x0, p.x1)).collect();
    assert!(
        found.primitives.len() >= 3
            && parts
                .iter()
                .any(|&(x0, x1)| (27..=30).contains(&x0) && (42..=45).contains(&x1)),
        "{parts:?}"
    );
}
