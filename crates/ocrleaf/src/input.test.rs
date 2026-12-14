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
fn a_page_below_200_dpi_is_enlarged_to_300_dpi() {
    let (scale, out) = collect(spec(2, 2, 100), &[vec![0, 100], vec![0, 100]]);
    assert_eq!((scale.width, scale.height, scale.dpi), (6, 6, 300));
    assert_eq!(out.len(), 6);
    assert_eq!(out[0], vec![0, 0, 33, 67, 100, 100]);
    assert_eq!(out[5], vec![0, 0, 33, 67, 100, 100]);

    let (scale, out) = collect(spec(2, 2, 60), &[vec![0, 0], vec![0, 0]]);
    assert_eq!((scale.width, scale.height, scale.dpi), (10, 10, 300));
    assert_eq!(out.len(), 10);
}

#[test]
fn every_dpi_below_200_reaches_300_and_boxes_map_back_exactly() {
    for dpi in [199, 175, 150, 100, 72, 50] {
        let (width, height) = (1000usize, 700usize);
        let resampler = Resampler::new(spec(width, height, dpi)).unwrap();
        let scale = resampler.scale();
        assert_eq!(scale.dpi, 300, "{dpi}");
        let expected = |size: usize| (size as u64 * 300 + u64::from(dpi) / 2) / u64::from(dpi);
        assert_eq!(scale.width as u64, expected(width), "{dpi}");
        assert_eq!(scale.height as u64, expected(height), "{dpi}");
        assert_eq!(
            scale.to_input(scale.width as f32, scale.height as f32),
            (width as f32, height as f32)
        );
        let (x, y) = scale.to_input(scale.width as f32 / 2.0, scale.height as f32 / 4.0);
        assert!((x - width as f32 / 2.0).abs() < 1.0 && (y - height as f32 / 4.0).abs() < 1.0);
        let ratio = scale.width as f64 / width as f64;
        assert!((ratio * f64::from(dpi) - 300.0).abs() < 300.0 / width as f64 + 0.5);
    }
}

#[test]
fn enlarging_blends_rows_and_keeps_a_flat_page_flat() {
    let (_, out) = collect(spec(1, 2, 100), &[vec![0], vec![200]]);
    assert_eq!(
        out,
        vec![
            vec![0; 3],
            vec![0; 3],
            vec![67; 3],
            vec![133; 3],
            vec![200; 3],
            vec![200; 3]
        ]
    );
    let (_, flat) = collect(spec(5, 3, 100), &vec![vec![77; 5]; 3]);
    assert_eq!(flat.len(), 9);
    assert!(
        flat.iter()
            .all(|row| row.len() == 15 && row.iter().all(|&v| v == 77))
    );
}

#[test]
fn rows_are_released_as_they_arrive() {
    let mut resampler = Resampler::new(spec(4, 6, 100)).unwrap();
    let mut seen = 0;
    for _ in 0..6 {
        resampler.push(&[9; 4], &mut |_| seen += 1).unwrap();
        assert!(seen >= 1);
    }
    assert_eq!(seen, 18);
    resampler.finish().unwrap();
}

#[test]
fn boxes_map_back_to_input_coordinates() {
    let scale = Resampler::new(spec(100, 50, 100)).unwrap().scale();
    assert_eq!((scale.width, scale.height), (300, 150));
    assert_eq!(scale.to_input(300.0, 150.0), (100.0, 50.0));
    assert_eq!(scale.to_input(150.0, 75.0), (50.0, 25.0));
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

#[test]
fn every_input_row_is_counted_at_the_input_width() {
    for (width, height, dpi) in [(1200, 600, 600), (300, 200, 300), (100, 50, 100)] {
        work::take();
        let rows = vec![vec![9; width]; height];
        collect(spec(width, height, dpi), &rows);
        assert!(work::take() >= (width * height) as u64, "{dpi}");
    }
}
