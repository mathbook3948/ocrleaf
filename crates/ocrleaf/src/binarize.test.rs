use super::*;

fn binarize(width: usize, height: usize, dpi: u32, level: impl Fn(usize, usize) -> u8) -> BitPage {
    let mut binarizer = Binarizer::new(width, height, dpi);
    for y in 0..height {
        let row: Vec<u8> = (0..width).map(|x| level(x, y)).collect();
        binarizer.push(&row);
    }
    binarizer.finish()
}

fn ink_count(bits: &BitPage) -> usize {
    (0..bits.height)
        .map(|y| {
            bits.row(y)
                .iter()
                .map(|w| w.count_ones() as usize)
                .sum::<usize>()
        })
        .sum()
}

fn threshold_says_ink(pixel: u8, sum: u64, squares: u64, count: u64, k: u64) -> bool {
    let spread = count * squares - sum * sum;
    let deviation_q8 = ((spread << 16) / (count * count)).isqrt();
    let mean_q8 = (sum << 8) / count;
    let factor_q16 = 65_536 - k + k * deviation_q8 / DYNAMIC_RANGE_Q8;
    let sauvola_q8 = (mean_q8 * factor_q16) >> 16;
    let threshold_q8 = sauvola_q8.min(mean_q8.saturating_sub((CAP_Q8 * deviation_q8) >> 8));
    u64::from(pixel) << 8 < threshold_q8
}

#[test]
fn a_pixel_is_ink_exactly_where_it_is_under_the_threshold() {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % below
    };
    let mut inked = 0;
    for round in 0..400_000 {
        let count = 1 + next(if round % 2 == 0 { 12 } else { 3_000 });
        let (low, span) = (next(256), 1 + next(256));
        let mut sum = 0;
        let mut squares = 0;
        let level = low + next(span.min(256 - low));
        let spread = 1 + next(span.min(256 - low));
        for at in 0..count.min(64) {
            let value = (level + (at * 7 + next(spread)) % spread).min(255);
            let weight = count / count.min(64) + u64::from(at < count % count.min(64));
            sum += value * weight;
            squares += value * value * weight;
        }
        let pixel = (level + next(spread + 40))
            .saturating_sub(next(60))
            .min(255) as u8;
        let expected = threshold_says_ink(pixel, sum, squares, count, SENSITIVITY_Q16);
        assert_eq!(
            is_ink(pixel, sum, squares, count),
            expected,
            "pixel {pixel} sum {sum} squares {squares} count {count}"
        );
        inked += usize::from(expected);
    }
    assert!((40_000..360_000).contains(&inked), "{inked}");
}

#[test]
fn flat_pages_hold_no_ink() {
    for level in [0u8, 128, 255] {
        let bits = binarize(120, 90, 300, |_, _| level);
        assert_eq!(bits.rows(), 90);
        assert_eq!(ink_count(&bits), 0);
    }
}

#[test]
fn a_dark_stroke_on_white_is_ink_and_the_rest_is_not() {
    let bits = binarize(300, 200, 300, |x, y| {
        if (100..104).contains(&x) && (50..150).contains(&y) {
            20
        } else {
            250
        }
    });
    for y in 0..200 {
        for x in 0..300 {
            let stroke = (100..104).contains(&x) && (50..150).contains(&y);
            assert_eq!(bits.get(x, y), stroke, "{x},{y}");
        }
    }
}

#[test]
fn a_stroke_is_found_on_a_dim_page_too() {
    let bits = binarize(300, 200, 300, |x, y| {
        if (100..104).contains(&x) && (50..150).contains(&y) {
            15
        } else {
            100
        }
    });
    assert_eq!(ink_count(&bits), 4 * 100);
}

#[test]
fn a_lighting_gradient_does_not_create_ink() {
    let bits = binarize(400, 300, 300, |x, y| (255 - (x + y) * 130 / 700) as u8);
    assert_eq!(ink_count(&bits), 0);
}

#[test]
fn the_output_is_the_same_every_time_and_covers_the_page() {
    let level = |x: usize, y: usize| ((x * 7 + y * 13 + (x * y) % 29) % 256) as u8;
    let first = binarize(77, 61, 300, level);
    let second = binarize(77, 61, 300, level);
    assert_eq!((first.width, first.height, first.rows()), (77, 61, 61));
    for y in 0..61 {
        assert_eq!(first.row(y), second.row(y));
        assert_eq!(first.row(y)[1] >> 13, 0);
    }
}

#[test]
fn pages_smaller_than_the_window_work() {
    for (width, height) in [(1, 1), (1, 40), (3, 2), (40, 1)] {
        let bits = binarize(
            width,
            height,
            300,
            |x, y| if (x + y) % 2 == 0 { 0 } else { 255 },
        );
        assert_eq!(bits.rows(), height);
    }
}

#[test]
fn the_window_scales_with_the_resolution() {
    assert_eq!(Binarizer::new(10, 10, 300).radius, 25);
    assert_eq!(Binarizer::new(10, 10, 200).radius, 17);
    assert_eq!(Binarizer::new(10, 10, 10).radius, 2);
}
