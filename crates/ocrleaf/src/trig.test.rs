use super::*;

#[test]
fn known_angles() {
    assert_eq!(sin_cos_q16(0), (0, 65536));
    assert_eq!(sin_cos_q16(90_000), (65536, 0));
    let (sin, cos) = sin_cos_q16(30_000);
    assert!((sin - 32_768).abs() <= 1 && (cos - 56_756).abs() <= 1);
    let (sin, cos) = sin_cos_q16(45_000);
    assert!((sin - 46_341).abs() <= 1 && (cos - 46_341).abs() <= 1);
}

#[test]
fn matches_the_float_functions_within_one_unit() {
    for milli in (-90_000..=90_000).step_by(137) {
        let radians = f64::from(milli) / 1000.0 * std::f64::consts::PI / 180.0;
        let (sin, cos) = sin_cos_q16(milli);
        assert!(
            (f64::from(sin) - radians.sin() * 65536.0).abs() <= 1.0,
            "{milli}"
        );
        assert!(
            (f64::from(cos) - radians.cos() * 65536.0).abs() <= 1.0,
            "{milli}"
        );
    }
}

#[test]
fn negative_angles_mirror_the_sine() {
    for milli in [1, 333, 5_000, 44_999] {
        let (sin, cos) = sin_cos_q16(milli);
        assert_eq!(sin_cos_q16(-milli), (-sin, cos));
    }
}

#[test]
fn a_baseline_at_the_frame_angle_lies_flat_in_the_frame() {
    let frame = Frame::new(5_000);
    let direction = (5.0f32.to_radians().cos(), 5.0f32.to_radians().sin());
    let (along, across) = frame.to_frame(direction.0 * 1000.0, direction.1 * 1000.0);
    assert!((along - 1000.0).abs() < 0.5);
    assert!(across.abs() < 0.5);
}

#[test]
fn a_positive_angle_runs_down_to_the_right_on_screen() {
    let frame = Frame::new(10_000);
    let (_, y) = frame.to_image(100.0, 0.0);
    assert!(y > 0.0);
}

#[test]
fn frame_round_trip() {
    let frame = Frame::new(-12_345);
    let (x, y) = frame.to_frame(812.0, 1500.0);
    let (back_x, back_y) = frame.to_image(x, y);
    assert!((back_x - 812.0).abs() < 0.1 && (back_y - 1500.0).abs() < 0.1);
}

#[test]
fn the_shares_of_a_frame_pixel_add_up_to_the_whole_of_it() {
    for milli in [0, 2_000, -15_000, 44_000] {
        let frame = Frame::new(milli);
        for (fx, fy) in [(0, 0), (17, 3), (250, 990)] {
            let shares: i64 = frame
                .page_cover(fx, fy, 2000, 2000)
                .iter()
                .map(|&(_, share)| share)
                .sum();
            assert_eq!(shares, COVER_FULL);
        }
    }
}

#[test]
fn the_cover_at_the_middle_quarter_is_the_cover_of_the_frame_pixel() {
    for milli in [0, 2_000, -15_000, 44_000] {
        let frame = Frame::new(milli);
        for (fx, fy) in [(0, 0), (17, 3), (250, 990)] {
            assert_eq!(
                frame.page_cover_at_quarter(4 * fx + 2, 4 * fy + 2, 2000, 2000),
                frame.page_cover(fx, fy, 2000, 2000)
            );
            for (qx, qy) in [(1, 1), (3, 1), (1, 3), (3, 3)] {
                let shares: i64 = frame
                    .page_cover_at_quarter(4 * fx + qx, 4 * fy + qy, 2000, 2000)
                    .iter()
                    .map(|&(_, share)| share)
                    .sum();
                assert_eq!(shares, COVER_FULL);
            }
        }
    }
}

#[test]
fn a_frame_pixel_of_an_upright_page_lies_on_one_page_pixel() {
    let frame = Frame::new(0);
    let cover = frame.page_cover(17, 3, 100, 100);
    let whole: Vec<(i64, i64)> = cover
        .iter()
        .filter(|&&(_, share)| share == COVER_FULL)
        .map(|&(pixel, _)| pixel)
        .collect();
    assert_eq!(whole, vec![frame.page_pixel(17, 3, 100, 100)]);
}
