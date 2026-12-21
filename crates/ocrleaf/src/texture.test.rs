use super::*;

fn read_of(height: f32, at: (f32, f32), glyphs: u32, permille: u32) -> LineRead {
    LineRead {
        x: at.0,
        y: at.1,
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
