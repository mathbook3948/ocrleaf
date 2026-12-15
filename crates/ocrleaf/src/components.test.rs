use super::*;
use crate::ALLOCATOR;
use crate::testkit::bits_from;

fn find(width: usize, height: usize, ink: impl Fn(usize, usize) -> bool) -> Vec<Component> {
    let mut found = extract(&bits_from(width, height, ink), 0, MAX_COMPONENTS);
    found.sort_by_key(|c| (c.y0, c.x0));
    found
}

fn rect(c: &Component) -> (u32, u32, u32, u32, u32) {
    (c.x0, c.y0, c.x1, c.y1, c.pixels)
}

#[test]
fn two_separate_blocks() {
    let found = find(100, 40, |x, y| {
        ((10..20).contains(&x) && (5..15).contains(&y))
            || ((50..60).contains(&x) && (20..25).contains(&y))
    });
    assert_eq!(rect(&found[0]), (10, 5, 20, 15, 100));
    assert_eq!(rect(&found[1]), (50, 20, 60, 25, 50));
    assert_eq!(found.len(), 2);
}

#[test]
fn diagonal_neighbours_join() {
    let found = find(10, 10, |x, y| x == y);
    assert_eq!(found.len(), 1);
    assert_eq!(rect(&found[0]), (0, 0, 10, 10, 10));
    let apart = find(10, 10, |x, y| x == y && x % 2 == 0);
    assert_eq!(apart.len(), 5);
}

#[test]
fn a_ring_is_one_component_and_a_dot_inside_is_another() {
    let found = find(30, 30, |x, y| {
        let outer = (5..25).contains(&x) && (5..25).contains(&y);
        let inner = (8..22).contains(&x) && (8..22).contains(&y);
        (outer && !inner) || (x == 15 && y == 15)
    });
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].pixels, 20 * 20 - 14 * 14);
}

#[test]
fn a_u_shape_merges_when_its_arms_meet() {
    let found = find(20, 12, |x, y| {
        (x == 2 && y < 10) || (x == 12 && y < 10) || (y == 9 && (2..=12).contains(&x))
    });
    assert_eq!(found.len(), 1);
    assert_eq!(rect(&found[0]), (2, 0, 13, 10, 10 + 10 + 9));
}

#[test]
fn runs_across_word_boundaries() {
    for (start, end) in [
        (0, 64),
        (60, 70),
        (63, 65),
        (64, 128),
        (0, 130),
        (127, 130),
        (129, 130),
    ] {
        let found = find(130, 3, |x, y| y == 1 && (start..end).contains(&x));
        assert_eq!(found.len(), 1, "{start}..{end}");
        assert_eq!(
            rect(&found[0]),
            (start as u32, 1, end as u32, 2, (end - start) as u32)
        );
    }
}

#[test]
fn an_empty_page_has_no_components() {
    assert!(find(70, 70, |_, _| false).is_empty());
    assert!(extract(&bits_from(1, 1, |_, _| false), 0, 10).is_empty());
}

#[test]
fn more_components_than_the_cap_keep_the_largest() {
    let bits = bits_from(100, 100, |x, y| {
        (x % 6 < 2 && y % 6 < 2) || (x % 6 == 3 && y % 6 == 3)
    });
    assert_eq!(extract(&bits, 0, 2500).len(), 289 + 289);
    let some = extract(&bits, 0, 289);
    assert_eq!(some.len(), 289);
    assert!(some.iter().all(|c| c.pixels == 4));
}

#[test]
fn specks_are_dropped_when_they_close() {
    let bits = bits_from(100, 40, |x, y| {
        ((10..20).contains(&x) && (5..15).contains(&y)) || (x == 50 && y == 20)
    });
    assert_eq!(extract(&bits, 0, 10).len(), 2);
    let found = extract(&bits, 2, 10);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].pixels, 100);
}

#[test]
fn memory_follows_the_live_components_and_not_all_of_them() {
    let bits = bits_from(400, 4000, |x, y| x % 4 < 2 && y % 4 < 2);
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let found = extract(&bits, 5, MAX_COMPONENTS);
    let peak = ALLOCATOR.thread_peak() - baseline;
    assert!(found.is_empty());
    assert!(peak < 64 << 10, "peak {peak}");
    assert_eq!(extract(&bits, 0, MAX_COMPONENTS).len(), 100 * 1000);
}

#[test]
fn pixel_counts_add_up_to_the_ink() {
    let ink = |x: usize, y: usize| (x * 31 + y * 17) % 11 < 4;
    let found = find(90, 70, ink);
    let total: u32 = found.iter().map(|c| c.pixels).sum();
    let expected = (0..70)
        .flat_map(|y| (0..90).map(move |x| (x, y)))
        .filter(|&(x, y)| ink(x, y))
        .count();
    assert_eq!(total as usize, expected);
}

#[test]
fn edges_count_every_pixel_side_that_faces_blank() {
    let block = find(30, 30, |x, y| (5..15).contains(&x) && (5..12).contains(&y));
    assert_eq!(block[0].edges, 2 * (10 + 7));
    let ring = find(30, 30, |x, y| {
        let outer = (5..25).contains(&x) && (5..25).contains(&y);
        let inner = (8..22).contains(&x) && (8..22).contains(&y);
        outer && !inner
    });
    assert_eq!(ring[0].edges, 4 * 20 + 4 * 14);
}

#[test]
fn edges_of_a_shape_a_row_crosses_twice_exceed_its_box_perimeter() {
    let letter_u = find(30, 30, |x, y| {
        (5..25).contains(&x) && (5..25).contains(&y) && !((10..20).contains(&x) && y < 20)
    });
    assert!(letter_u[0].edges > 2 * (20 + 20));
}

#[test]
fn ink_tells_letters_bars_and_marks_apart() {
    let letter_u = find(60, 60, |x, y| {
        (10..50).contains(&x) && (10..50).contains(&y) && !((20..40).contains(&x) && y < 40)
    });
    assert_eq!(letter_u[0].ink(), Ink::Letter);
    let bar = find(60, 60, |x, y| {
        (28..32).contains(&x) && (10..50).contains(&y)
    });
    assert_eq!(bar[0].ink(), Ink::Bar);
    let blob = find(60, 60, |x, y| {
        (20..40).contains(&x) && (20..40).contains(&y)
    });
    assert_eq!(blob[0].ink(), Ink::Mark);
}

#[test]
fn a_diamond_is_a_mark_and_a_cross_or_a_thick_stem_is_a_bar() {
    let diamond = find(60, 60, |x, y| {
        (x as i32 - 30).abs() + (y as i32 - 30).abs() <= 14
    });
    assert_eq!(diamond[0].ink(), Ink::Mark);
    let cross = find(60, 60, |x, y| {
        ((28..32).contains(&x) && (10..50).contains(&y))
            || ((28..32).contains(&y) && (10..50).contains(&x))
    });
    assert_eq!(cross[0].ink(), Ink::Bar);
    let stem = find(60, 60, |x, y| {
        (26..33).contains(&x) && (20..34).contains(&y)
    });
    assert_eq!(stem[0].ink(), Ink::Bar);
}

#[test]
fn pixels_that_touch_only_at_corners_are_dust() {
    let chain = find(40, 40, |x, y| x == y);
    assert!(chain[0].is_dust());
    let stroke = find(40, 40, |x, y| (10..14).contains(&x) && (5..35).contains(&y));
    assert!(!stroke[0].is_dust());
}
