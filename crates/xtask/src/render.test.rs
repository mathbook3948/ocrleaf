use super::*;

fn dot() -> Vec<f32> {
    let mut canvas = vec![0f32; 100];
    canvas[5 * 10 + 5] = 1.0;
    canvas
}

#[test]
fn random_variants_repeat_for_a_seed_and_stay_in_range() {
    let mut first = SplitMix64::new(9);
    let mut second = SplitMix64::new(9);
    for _ in 0..50 {
        let (a, b) = (Variant::random(&mut first), Variant::random(&mut second));
        assert_eq!(a, b);
        assert!(a.degrees.abs() <= 1.5 + 1e-9);
        assert!((-1..=1).contains(&a.morph));
    }
}

#[test]
fn no_rotation_keeps_the_canvas() {
    assert_eq!(rotate(&dot(), 10, 0.0), dot());
}

#[test]
fn a_quarter_degree_rotation_keeps_most_of_a_dot() {
    let turned = rotate(&dot(), 10, 0.5);
    let total: f32 = turned.iter().sum();
    assert!((total - 1.0).abs() < 0.05);
}

#[test]
fn blur_spreads_but_keeps_the_mass() {
    let blurred = blur(&dot(), 10);
    assert!((blurred.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    assert!(blurred[55] < 1.0 && blurred[56] > 0.0);
}

#[test]
fn dilation_grows_and_erosion_shrinks() {
    let mut ink = vec![0u8; 100];
    for y in 3..7 {
        for x in 3..7 {
            ink[y * 10 + x] = 1;
        }
    }
    let grown: u32 = morph(&ink, 10, 1).iter().map(|&v| u32::from(v)).sum();
    let shrunk: u32 = morph(&ink, 10, -1).iter().map(|&v| u32::from(v)).sum();
    assert_eq!((grown, shrunk), (16 + 16, 4));
}

#[test]
fn crop_returns_the_tight_box_or_nothing() {
    let mut ink = vec![0u8; 100];
    ink[2 * 10 + 3] = 1;
    ink[4 * 10 + 6] = 1;
    let (cropped, width, height) = crop(&ink, 10).unwrap();
    assert_eq!((width, height, cropped.len()), (4, 3, 12));
    assert!(crop(&[0u8; 100], 10).is_none());
}
