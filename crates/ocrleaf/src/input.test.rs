use super::*;

fn collect(spec: PageSpec, rows: &[Vec<u8>]) -> (Scale, Vec<Vec<u8>>) {
    let mut resampler = Resampler::new(spec).unwrap();
    let mut out: Vec<Vec<u8>> = Vec::new();
    for row in rows {
        resampler
            .push(row, &mut |normalized| out.push(normalized.to_vec()))
            .unwrap();
    }
    resampler.finish().unwrap();
    (resampler.scale(), out)
}

fn spec(width: usize, height: usize, dpi: u32) -> PageSpec {
    PageSpec { width, height, dpi }
}

#[test]
fn a_page_between_200_and_300_dpi_passes_through() {
    let rows = vec![vec![1, 2, 3], vec![4, 5, 6]];
    let (scale, out) = collect(spec(3, 2, 250), &rows);
    assert_eq!(out, rows);
    assert_eq!((scale.width, scale.height, scale.dpi), (3, 2, 250));
}

#[test]
fn a_page_above_300_dpi_is_averaged_down_by_area() {
    let rows: Vec<Vec<u8>> = (0..8)
        .map(|y| vec![if y % 2 == 0 { 0 } else { 200 }; 8])
        .collect();
    let (scale, out) = collect(spec(8, 8, 600), &rows);
    assert_eq!((scale.width, scale.height, scale.dpi), (4, 4, 300));
    assert!(out.iter().all(|row| row.iter().all(|&v| v == 100)));
    assert_eq!(out.len(), 4);
}

#[test]
fn downscaling_by_a_fraction_keeps_the_mean_and_the_row_count() {
    let rows: Vec<Vec<u8>> = (0..37)
        .map(|y| (0..41).map(|x| ((x * 5 + y * 3) % 256) as u8).collect())
        .collect();
    let (scale, out) = collect(spec(41, 37, 450), &rows);
    assert_eq!((scale.width, scale.height), (27, 25));
    assert_eq!(out.len(), 25);
    let mean = |rows: &[Vec<u8>]| {
        rows.iter().flatten().map(|&v| f64::from(v)).sum::<f64>()
            / (rows.len() * rows[0].len()) as f64
    };
    assert!((mean(&rows) - mean(&out)).abs() < 2.0);
}

#[test]
fn a_page_below_200_dpi_is_enlarged_by_a_whole_factor() {
    let (scale, out) = collect(spec(2, 2, 100), &[vec![0, 100], vec![0, 100]]);
    assert_eq!((scale.width, scale.height, scale.dpi), (4, 4, 200));
    assert_eq!(out.len(), 4);
    assert_eq!(out[0], vec![0, 25, 75, 100]);
    assert_eq!(out[3], vec![0, 25, 75, 100]);

    let (scale, _) = collect(spec(2, 2, 60), &[vec![0, 0], vec![0, 0]]);
    assert_eq!((scale.width, scale.dpi), (8, 240));
}

#[test]
fn enlarging_blends_rows_and_keeps_a_flat_page_flat() {
    let (_, out) = collect(spec(1, 2, 100), &[vec![0], vec![200]]);
    assert_eq!(
        out,
        vec![vec![0, 0], vec![50, 50], vec![150, 150], vec![200, 200]]
    );
    let (_, flat) = collect(spec(5, 3, 100), &vec![vec![77; 5]; 3]);
    assert_eq!(flat.len(), 6);
    assert!(flat.iter().all(|row| row.iter().all(|&v| v == 77)));
}

#[test]
fn rows_are_released_as_they_arrive() {
    let mut resampler = Resampler::new(spec(4, 6, 100)).unwrap();
    let mut seen = 0;
    for _ in 0..6 {
        resampler.push(&[9; 4], &mut |_| seen += 1).unwrap();
        assert!(seen >= 1);
    }
    assert_eq!(seen, 12);
}

#[test]
fn boxes_map_back_to_input_coordinates() {
    let scale = Resampler::new(spec(100, 50, 100)).unwrap().scale();
    assert_eq!(scale.to_input(200.0, 100.0), (100.0, 50.0));
    let scale = Resampler::new(spec(1200, 600, 600)).unwrap().scale();
    assert_eq!(scale.to_input(600.0, 300.0), (1200.0, 600.0));
    assert_eq!(scale.pixels(60), 60);
}

#[test]
fn bad_pages_and_rows_are_refused() {
    assert_eq!(
        Resampler::new(spec(0, 5, 300)).unwrap_err(),
        StageError::InvalidPage
    );
    assert_eq!(
        Resampler::new(spec(5, 0, 300)).unwrap_err(),
        StageError::InvalidPage
    );
    assert_eq!(
        Resampler::new(spec(5, 5, 0)).unwrap_err(),
        StageError::InvalidPage
    );
    assert_eq!(
        Resampler::new(spec(1_000_000, 1_000_000, 300)).unwrap_err(),
        StageError::TooLarge
    );
    assert_eq!(
        Resampler::new(spec(20_000, 20_000, 300)).unwrap_err(),
        StageError::TooLarge
    );
    assert_eq!(
        Resampler::new(spec(1000, 1000, 1)).unwrap_err(),
        StageError::TooLarge
    );
    let mut resampler = Resampler::new(spec(3, 1, 300)).unwrap();
    assert_eq!(
        resampler.push(&[0, 0], &mut |_| {}),
        Err(StageError::BadRows)
    );
    resampler.push(&[0, 0, 0], &mut |_| {}).unwrap();
    assert_eq!(
        resampler.push(&[0, 0, 0], &mut |_| {}),
        Err(StageError::BadRows)
    );
    let unfinished = Resampler::new(spec(3, 2, 300)).unwrap();
    assert_eq!(unfinished.finish(), Err(StageError::BadRows));
}
