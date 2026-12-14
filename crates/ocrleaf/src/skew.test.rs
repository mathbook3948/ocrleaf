use super::*;
use crate::testkit::component;
use crate::testkit::scale_300;

fn lines_at(degrees: f64, glyph: u32) -> Vec<Component> {
    let slope = degrees.to_radians().tan();
    let mut parts = Vec::new();
    for line in 0..16 {
        let base = 1500.0 + f64::from(line) * 90.0;
        for glyph_index in 0..40 {
            let x = 250.0 + f64::from(glyph_index) * 50.0;
            let x = x + f64::from((glyph_index * 7 + line) % 5);
            let bottom = base + x * slope + f64::from((glyph_index * 3 + line) % 4);
            let (x, bottom) = (x as u32, bottom as u32);
            parts.push(component(x, bottom - glyph, x + glyph, bottom));
        }
    }
    parts
}

fn estimate_degrees(degrees: f64) -> f32 {
    let parts = lines_at(degrees, 40);
    estimate(&parts, scale_300(2480, 6000)).degrees()
}

#[test]
fn straight_lines_have_no_skew() {
    assert!(estimate_degrees(0.0).abs() < 0.1);
}

#[test]
fn recovers_angles_of_both_signs() {
    for degrees in [0.5, 2.0, 5.0, 15.0, 30.0, -0.5, -2.0, -5.0, -15.0, -30.0] {
        let found = f64::from(estimate_degrees(degrees));
        assert!((found - degrees).abs() < 0.15, "{degrees} gave {found}");
    }
}

#[test]
fn baselines_running_down_to_the_right_are_positive() {
    assert!(estimate_degrees(3.0) > 2.5);
    assert!(estimate_degrees(-3.0) < -2.5);
}

#[test]
fn too_few_components_give_zero() {
    let scale = scale_300(2480, 6000);
    assert_eq!(estimate(&[], scale), Skew::default());
    assert_eq!(
        estimate(&[component(10, 10, 50, 50)], scale),
        Skew::default()
    );
}

#[test]
fn the_estimate_is_repeatable() {
    let parts = lines_at(1.37, 40);
    let scale = scale_300(2480, 6000);
    assert_eq!(estimate(&parts, scale), estimate(&parts, scale));
}

#[test]
fn small_pieces_do_not_pull_the_angle() {
    let mut parts = lines_at(2.0, 40);
    for index in 0..200u32 {
        let x = 300 + index * 9 % 2000;
        let y = 400 + index * 137 % 1800;
        parts.push(component(x, y, x + 6, y + 6));
    }
    let found = estimate(&parts, scale_300(2480, 6000)).degrees();
    assert!((found - 2.0).abs() < 0.15);
}
