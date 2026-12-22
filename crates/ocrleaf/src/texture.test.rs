use super::*;

fn read_of(height: f32, at: (f32, f32), glyphs: u32, permille: u32) -> LineRead {
    LineRead {
        x: at.0,
        y: at.1,
        width: glyphs as f32 * height,
        height,
        glyphs,
        kept: glyphs,
        permille,
    }
}

fn read(at: (f32, f32), glyphs: u32, permille: u32) -> LineRead {
    read_of(30.0, at, glyphs, permille)
}

fn scattered(count: usize, origin: f32, glyphs: u32, permille: u32) -> Vec<LineRead> {
    (0..count)
        .map(|index| {
            let height = [12.0, 60.0, 25.0, 80.0, 18.0, 45.0][index % 6];
            let at = (origin + 40.0 * index as f32, origin + 25.0 * index as f32);
            read_of(height, at, glyphs, permille)
        })
        .collect()
}

fn paragraph(count: usize, glyphs: u32, permille: u32) -> Vec<LineRead> {
    (0..count)
        .map(|index| read((300.0, 100.0 + 40.0 * index as f32), glyphs, permille))
        .collect()
}

#[test]
fn a_cluster_of_short_poor_lines_of_every_size_is_texture() {
    let reads = scattered(6, 100.0, 3, 150);
    assert_eq!(texture_lines(&reads), vec![true; 6]);
}

#[test]
fn poor_lines_of_one_size_are_a_damaged_page_and_not_texture() {
    let reads = paragraph(6, 3, 150);
    assert_eq!(texture_lines(&reads), vec![false; 6]);
}

#[test]
fn a_poor_label_beside_lines_that_read_well_is_kept() {
    let mut reads = paragraph(5, 30, 800);
    reads.push(read((300.0, 330.0), 3, 100));
    assert!(texture_lines(&reads).iter().all(|texture| !texture));
}

#[test]
fn a_long_line_is_text_however_it_matches() {
    let mut reads = scattered(5, 100.0, 40, 200);
    reads.push(read((300.0, 330.0), 3, 100));
    assert!(texture_lines(&reads).iter().all(|texture| !texture));
}

#[test]
fn a_long_line_whose_words_the_page_drops_vouches_for_nothing() {
    let mut reads = scattered(6, 100.0, 3, 150);
    reads.push(LineRead {
        kept: 0,
        ..read_of(30.0, (220.0, 180.0), 12, 40)
    });
    assert_eq!(texture_lines(&reads), vec![true; 7]);
    reads[6].kept = 12;
    assert!(!texture_lines(&reads)[6]);
    assert!(texture_lines(&reads)[..6].iter().any(|texture| !texture));
}

#[test]
fn a_short_line_that_matches_well_in_the_middle_of_a_texture_is_texture() {
    let mut reads = scattered(6, 100.0, 3, 150);
    reads.push(read_of(30.0, (220.0, 180.0), 3, 480));
    assert_eq!(texture_lines(&reads), vec![true; 7]);
}

#[test]
fn a_short_line_that_matches_as_much_as_a_long_line_stands_in_a_texture() {
    let mut reads = scattered(6, 100.0, 3, 150);
    reads.push(read_of(30.0, (220.0, 180.0), 5, 650));
    let verdict = texture_lines(&reads);
    assert!(!verdict[6]);
    assert_eq!(verdict[..6], [true; 6]);
}

#[test]
fn short_lines_that_match_well_together_are_text_beside_a_texture() {
    let mut reads = scattered(6, 100.0, 3, 150);
    reads.extend(scattered(3, 120.0, 3, 800));
    let verdict = texture_lines(&reads);
    assert!(verdict[6..].iter().all(|texture| !texture));
}

fn blobs(count: usize) -> Vec<LineRead> {
    (0..count)
        .map(|index| LineRead {
            width: 320.0,
            ..read_of(300.0, (200.0 + 150.0 * index as f32, 400.0), 2, 250)
        })
        .collect()
}

#[test]
fn poor_lines_of_one_size_that_run_through_each_other_are_texture() {
    assert_eq!(texture_lines(&blobs(6)), vec![true; 6]);
}

#[test]
fn poor_lines_of_one_size_that_stand_side_by_side_are_kept() {
    let mut reads = blobs(6);
    for (index, read) in reads.iter_mut().enumerate() {
        read.x = 200.0 + 400.0 * index as f32;
    }
    assert_eq!(texture_lines(&reads), vec![false; 6]);
}

fn boxed(center: (f32, f32), size: (f32, f32)) -> LineRead {
    LineRead {
        width: size.0,
        ..read_of(size.1, center, 2, 250)
    }
}

#[test]
fn lines_that_share_ground_cross_and_lines_that_only_touch_do_not() {
    let reads = [
        boxed((100.0, 100.0), (100.0, 40.0)),
        boxed((180.0, 100.0), (100.0, 40.0)),
        boxed((100.0, 140.0), (100.0, 40.0)),
        boxed((500.0, 100.0), (60.0, 300.0)),
        boxed((500.0, 20.0), (300.0, 20.0)),
        boxed((900.0, 900.0), (50.0, 50.0)),
    ];
    assert_eq!(
        crossing_lines(&reads),
        [true, true, false, true, true, false]
    );
}

#[test]
fn crossing_lines_are_the_ones_whose_boxes_share_ground_with_another() {
    let mut state = 7u32;
    let mut next = |below: u32| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        ((state >> 8) % below) as f32
    };
    for round in 0..40 {
        let reads: Vec<LineRead> = (0..30 + round)
            .map(|_| {
                let center = (next(60) * 10.0, next(60) * 10.0);
                boxed(center, (next(9) * 10.0, next(9) * 10.0))
            })
            .collect();
        let plain: Vec<bool> = reads
            .iter()
            .enumerate()
            .map(|(index, read)| {
                reads.iter().enumerate().any(|(other, held)| {
                    other != index
                        && (read.x - held.x).abs() * 2.0 < read.width + held.width
                        && (read.y - held.y).abs() * 2.0 < read.height + held.height
                        && read.width.min(read.height) > 0.0
                        && held.width.min(held.height) > 0.0
                })
            })
            .collect();
        assert_eq!(crossing_lines(&reads), plain, "round {round}");
    }
}

#[test]
fn the_work_of_finding_crossing_lines_grows_with_the_lines_and_not_with_their_square() {
    let specks = |count: usize| -> Vec<LineRead> {
        let mut reads = vec![boxed((5000.0, 100.0), (9000.0, 400.0))];
        reads.extend((0..count).map(|index| {
            let at = (
                10.0 * (index % 100) as f32,
                1000.0 + 10.0 * (index / 100) as f32,
            );
            boxed(at, (4.0, 4.0))
        }));
        reads
    };
    let work_of = |count: usize| {
        let reads = specks(count);
        crate::work::take();
        assert!(crossing_lines(&reads).iter().all(|crossed| !crossed));
        crate::work::take()
    };
    let (small, large) = (work_of(2_000), work_of(8_000));
    assert!(small > 0);
    assert!(large < 6 * small, "{small} {large}");
}

#[test]
fn a_few_poor_lines_are_not_enough_to_call_a_texture() {
    let reads = scattered(3, 100.0, 2, 100);
    assert_eq!(texture_lines(&reads), vec![false; 3]);
}

#[test]
fn poor_lines_far_from_text_are_texture_while_the_text_stays() {
    let mut reads = paragraph(5, 30, 800);
    reads.extend(scattered(6, 5000.0, 2, 100));
    let verdict = texture_lines(&reads);
    assert!(verdict[..5].iter().all(|texture| !texture));
    assert!(verdict[5..].iter().all(|texture| *texture));
}

#[test]
fn no_lines_give_no_verdicts() {
    assert!(texture_lines(&[]).is_empty());
}

#[test]
fn the_lines_around_a_line_do_not_depend_on_where_the_page_starts() {
    let reach = 30.0 * REACH_PERCENT / 100.0;
    let near = reach * 0.8;
    for step in 0..40 {
        let shift = reach * step as f32 / 20.0;
        let at = |x: f32, y: f32| (x + shift, y + shift);
        let reads = [
            read_of(30.0, at(0.0, 0.0), 1, 600),
            read_of(12.0, at(near, 0.0), 3, 100),
            read_of(30.0, at(-near, 0.0), 3, 100),
            read_of(80.0, at(0.0, near), 3, 100),
        ];
        assert!(texture_lines(&reads)[0], "shift {shift}");
        let apart: Vec<LineRead> = reads
            .iter()
            .enumerate()
            .map(|(index, read)| LineRead {
                x: read.x + if index == 1 { reach } else { 0.0 },
                ..*read
            })
            .collect();
        assert!(!texture_lines(&apart)[0], "shift {shift}");
    }
}
