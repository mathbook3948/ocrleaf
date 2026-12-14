use super::*;

fn flat(width: usize, height: usize, level: u8) -> Page {
    Page {
        image: GrayImage::filled(width, height, level),
        truth: Truth::default(),
    }
}

#[test]
fn noise_is_seeded() {
    let page = flat(32, 32, 128);
    let a = Degradation::Noise { amplitude: 20 }.apply(&page, 1);
    let b = Degradation::Noise { amplitude: 20 }.apply(&page, 1);
    let c = Degradation::Noise { amplitude: 20 }.apply(&page, 2);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert!(a.image.pixels.iter().all(|&p| (108..=148).contains(&p)));
    assert!(a.image.pixels.iter().any(|&p| p != 128));
}

#[test]
fn zero_noise_changes_nothing() {
    let page = flat(8, 8, 90);
    assert_eq!(Degradation::Noise { amplitude: 0 }.apply(&page, 5), page);
}

#[test]
fn contrast_stretches_around_mid_gray_and_shifts() {
    let mut page = flat(2, 1, 0);
    page.image.set(1, 0, 138);
    let out = Degradation::Contrast {
        percent: 50,
        shift: 10,
    }
    .apply(&page, 0);
    assert_eq!(out.image.pixels, vec![74, 143]);
}

#[test]
fn contrast_clamps() {
    let page = flat(1, 1, 250);
    let out = Degradation::Contrast {
        percent: 300,
        shift: 0,
    }
    .apply(&page, 0);
    assert_eq!(out.image.get(0, 0), 255);
}

#[test]
fn lighting_darkens_toward_the_bottom_right() {
    let page = flat(100, 100, 255);
    let out = Degradation::Lighting { strength: 150 }.apply(&page, 0);
    assert_eq!(out.image.get(0, 0), 255);
    assert!(out.image.get(99, 99) < 120);
    assert!(out.image.get(50, 50) > out.image.get(99, 99));
    assert!(out.image.get(50, 50) < out.image.get(0, 0));
}

#[test]
fn blur_keeps_a_flat_page_flat() {
    let page = flat(20, 10, 77);
    assert_eq!(Degradation::Blur { radius: 3 }.apply(&page, 0), page);
}

#[test]
fn blur_spreads_a_dark_dot_and_keeps_its_mass() {
    let mut page = flat(41, 41, 255);
    page.image.set(20, 20, 0);
    let out = Degradation::Blur { radius: 2 }.apply(&page, 0);
    let dark_before: u32 = page.image.pixels.iter().map(|&p| 255 - u32::from(p)).sum();
    let dark_after: u32 = out.image.pixels.iter().map(|&p| 255 - u32::from(p)).sum();
    assert!(out.image.get(20, 20) > 200);
    assert!(out.image.get(22, 20) < 255);
    assert!(dark_after.abs_diff(dark_before) < dark_before / 5 + 20);
}

#[test]
fn zero_radius_blur_is_the_identity() {
    let mut page = flat(5, 5, 255);
    page.image.set(2, 2, 0);
    assert_eq!(Degradation::Blur { radius: 0 }.apply(&page, 0), page);
}

#[test]
fn pixel_degradations_keep_the_truth() {
    let mut page = flat(4, 4, 255);
    page.truth.lines.push(crate::truth::TruthLine {
        block: 0,
        kind: crate::truth::BlockKind::Title,
        rect: crate::rect::Rect::new(0.0, 0.0, 2.0, 2.0),
        text: "t".to_string(),
    });
    let out = Degradation::Blur { radius: 1 }.apply(&page, 0);
    assert_eq!(out.truth, page.truth);
}
