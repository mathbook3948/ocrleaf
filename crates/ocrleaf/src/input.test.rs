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
fn a_page_at_300_dpi_passes_through() {
    let rows = vec![vec![1, 2, 3], vec![4, 5, 6]];
    let (scale, out) = collect(spec(3, 2, 300), &rows);
    assert_eq!(out, rows);
    assert_eq!((scale.width, scale.height, scale.dpi), (3, 2, 300));
}

#[test]
fn a_page_just_below_300_dpi_is_enlarged_to_it() {
    let rows = vec![vec![90; 250]; 250];
    let (scale, out) = collect(spec(250, 250, 250), &rows);
    assert_eq!((scale.width, scale.height, scale.dpi), (300, 300, 300));
    assert_eq!(out.len(), 300);
    assert!(
        out.iter()
            .all(|row| row.len() == 300 && row.iter().all(|&v| v == 90))
    );
}

#[test]
fn a_page_too_large_to_enlarge_is_read_at_its_own_resolution_from_200_dpi_up() {
    for dpi in [200, 250, 280] {
        let scale = scale_of(spec(6000, 6000, dpi)).unwrap();
        assert_eq!(
            (scale.width, scale.height, scale.dpi),
            (6000, 6000, dpi),
            "{dpi}"
        );
    }
    let scale = scale_of(spec(6000, 6000, 299)).unwrap();
    assert_eq!((scale.width, scale.height, scale.dpi), (6020, 6020, 300));
    assert_eq!(
        scale_of(spec(6000, 6000, 199)).unwrap_err(),
        StageError::TooLarge
    );
    assert_eq!(
        scale_of(spec(7000, 7000, 250)).unwrap_err(),
        StageError::TooLarge
    );
    let rows = vec![vec![7u8; 6000]; 2];
    let mut resampler = Resampler::new(spec(6000, 6000, 250)).unwrap();
    let mut out: Vec<Vec<u8>> = Vec::new();
    for row in &rows {
        resampler
            .push(row, &mut |row: &[u8]| out.push(row.to_vec()))
            .unwrap();
    }
    assert_eq!(out, rows);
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
fn a_page_below_300_dpi_is_enlarged_to_it_under_the_window() {
    let (scale, out) = collect(spec(2, 2, 100), &[vec![0, 100], vec![0, 100]]);
    assert_eq!((scale.width, scale.height, scale.dpi), (6, 6, 300));
    assert_eq!(out.len(), 6);
    assert_eq!(out[0], vec![0, 0, 30, 70, 100, 112]);
    assert_eq!(out[5], vec![0, 0, 30, 70, 100, 112]);

    let (scale, out) = collect(spec(2, 2, 60), &[vec![0, 0], vec![0, 0]]);
    assert_eq!((scale.width, scale.height, scale.dpi), (10, 10, 300));
    assert_eq!(out.len(), 10);
}

#[test]
fn every_dpi_below_300_reaches_it_and_boxes_map_back_exactly() {
    for dpi in [299, 250, 200, 199, 175, 150, 100, 72, 50] {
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
fn enlarging_keeps_a_step_steep_and_a_flat_page_flat() {
    let (_, out) = collect(spec(1, 2, 100), &[vec![0], vec![200]]);
    assert_eq!(
        out,
        vec![
            vec![0; 3],
            vec![0; 3],
            vec![60; 3],
            vec![140; 3],
            vec![200; 3],
            vec![223; 3]
        ]
    );
    for dpi in [199, 150, 100, 72] {
        let (_, flat) = collect(spec(5, 9, dpi), &vec![vec![77; 5]; 9]);
        assert!(flat.iter().flatten().all(|&v| v == 77), "{dpi}");
    }
}

#[test]
fn a_gap_one_pixel_wide_between_two_strokes_keeps_its_contrast() {
    let row = vec![255, 255, 40, 40, 120, 40, 40, 255, 255];
    let (_, out) = collect(spec(9, 1, 150), &[row]);
    let gap = out[0][8..10].iter().copied().max().unwrap();
    let stroke = out[0][4..8].iter().copied().min().unwrap();
    assert!(gap - stroke >= 120 - 40, "{:?}", out[0]);
}

#[test]
fn the_ripple_a_pixel_away_from_a_stroke_edge_stays_within_a_twentieth_of_the_step() {
    let (ink, paper) = (30u8, 230u8);
    let allowed = (paper - ink) / 20;
    for dpi in [72, 100, 150, 199] {
        let row: Vec<u8> = (0..24).map(|x| if x < 12 { ink } else { paper }).collect();
        let (_, out) = collect(spec(24, 1, dpi), &[row]);
        let edge = out[0].len() / 2;
        let pixel = 300usize.div_ceil(dpi as usize);
        assert!(
            out[0][..edge - pixel].iter().all(|&v| v <= ink + allowed),
            "{dpi} {:?}",
            out[0]
        );
        assert!(
            out[0][edge + pixel..].iter().all(|&v| v >= paper - allowed),
            "{dpi} {:?}",
            out[0]
        );
        let middle = ink / 2 + paper / 2;
        let crossings = out[0]
            .windows(2)
            .filter(|pair| (pair[0] < middle) != (pair[1] < middle))
            .count();
        assert_eq!(crossings, 1, "{dpi} {:?}", out[0]);
    }
}

#[test]
fn the_window_is_one_at_its_centre_and_nothing_at_every_other_pixel() {
    assert_eq!(kernel(0), ANGLE_ONE);
    for pixels in 1..=LOBES {
        assert!(
            kernel(pixels * ANGLE_ONE).abs() < ANGLE_ONE >> 20,
            "{pixels}"
        );
    }
    assert!((sine(ANGLE_ONE / 2) - ANGLE_ONE).abs() < ANGLE_ONE >> 20);
    assert!((sine(3 * ANGLE_ONE / 2) + ANGLE_ONE).abs() < ANGLE_ONE >> 20);
}

#[test]
fn rows_are_released_as_they_arrive() {
    let mut resampler = Resampler::new(spec(4, 6, 100)).unwrap();
    let mut seen = 0;
    for pushed in 1..=6 {
        resampler.push(&[9; 4], &mut |_| seen += 1).unwrap();
        assert!(seen + 3 * LOBES as usize >= 3 * pushed, "{pushed}");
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
