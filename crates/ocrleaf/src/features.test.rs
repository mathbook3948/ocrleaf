use super::*;

fn bar(width: usize, height: usize) -> Vec<u8> {
    vec![1; width * height]
}

fn features_of(raster: &[u8], width: usize, height: usize) -> Feature {
    let mut scratch = Scratch::new();
    let mut out = [0i16; FEATURE_DIM];
    extract(raster, width, height, &mut scratch, &mut out);
    out
}

fn distance(a: &Feature, b: &Feature) -> i64 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| (i64::from(x) - i64::from(y)).pow(2))
        .sum()
}

#[test]
fn isqrt_rounds_down() {
    for value in [0u64, 1, 2, 3, 4, 15, 16, 17, 99_999, 1 << 40, u64::MAX] {
        let root = isqrt(value);
        assert!(u128::from(root).pow(2) <= u128::from(value));
        assert!(u128::from(root + 1).pow(2) > u128::from(value));
    }
}

#[test]
fn features_have_unit_length() {
    let feature = features_of(&bar(20, 30), 20, 30);
    let energy: i64 = feature.iter().map(|&v| i64::from(v).pow(2)).sum();
    let norm = (energy as f64).sqrt();
    assert!((norm - FEATURE_NORM as f64).abs() < FEATURE_NORM as f64 * 0.01);
}

#[test]
fn the_same_raster_gives_the_same_features() {
    let raster: Vec<u8> = (0..24 * 30).map(|i| u8::from(i % 7 < 3)).collect();
    assert_eq!(features_of(&raster, 24, 30), features_of(&raster, 24, 30));
}

#[test]
fn size_does_not_matter_but_shape_does() {
    let small = features_of(&bar(10, 20), 10, 20);
    let large = features_of(&bar(40, 80), 40, 80);
    let wide = features_of(&bar(40, 10), 40, 10);
    assert!(distance(&small, &large) < distance(&small, &wide) / 4);
}

#[test]
fn an_empty_or_oversized_raster_gives_zeros() {
    assert_eq!(features_of(&[], 0, 0), [0i16; FEATURE_DIM]);
    let big = vec![1u8; (RASTER_SIDE + 1) * 4];
    assert_eq!(features_of(&big, RASTER_SIDE + 1, 4), [0i16; FEATURE_DIM]);
}

#[test]
fn a_blank_raster_has_no_gradient() {
    assert_eq!(features_of(&[0u8; 100], 10, 10), [0i16; FEATURE_DIM]);
}

#[test]
fn extraction_work_is_the_same_for_every_glyph_of_one_size() {
    crate::work::take();
    features_of(&bar(20, 20), 20, 20);
    let first = crate::work::take();
    features_of(&bar(20, 20), 20, 20);
    assert_eq!(first, crate::work::take());
}
