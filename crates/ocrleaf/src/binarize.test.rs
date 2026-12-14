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

#[test]
fn integer_square_root_is_exact() {
    for value in (0..70_000u64).chain([u64::MAX, 1 << 62, (1 << 40) + 12345]) {
        let root = isqrt(value);
        assert!(root * root <= value);
        assert!(u128::from(root + 1) * u128::from(root + 1) > u128::from(value));
    }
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
