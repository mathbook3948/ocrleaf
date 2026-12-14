use super::*;
use crate::truth::BlockKind;
use crate::truth::TruthChar;
use crate::truth::TruthLine;

fn page_with_box(width: usize, height: usize, rect: Rect) -> Page {
    let mut image = GrayImage::filled(width, height, 255);
    for y in rect.y0 as usize..rect.y1 as usize {
        for x in rect.x0 as usize..rect.x1 as usize {
            image.set(x, y, 0);
        }
    }
    let truth = Truth {
        lines: vec![TruthLine {
            block: 0,
            kind: BlockKind::Paragraph,
            rect,
            text: "x".to_string(),
        }],
        chars: vec![TruthChar {
            line: 0,
            index: 0,
            rect,
            ch: 'x',
        }],
    };
    Page { image, truth }
}

#[test]
fn sin_cos_matches_std() {
    for degrees in [-45.0f32, -15.0, -2.0, 0.0, 0.5, 5.0, 30.0, 45.0] {
        let radians = degrees * PI / 180.0;
        let (sin, cos) = sin_cos(radians);
        assert!((sin - radians.sin()).abs() < 1e-6);
        assert!((cos - radians.cos()).abs() < 1e-6);
    }
}

#[test]
fn quarter_turn_moves_the_top_left_pixel_to_the_top_right() {
    let mut page = page_with_box(4, 2, Rect::new(0.0, 0.0, 1.0, 1.0));
    page.image.set(1, 0, 100);
    let turned = rotate(&page, 90.0);
    assert_eq!((turned.image.width, turned.image.height), (2, 4));
    assert_eq!(turned.image.get(1, 0), 0);
    assert_eq!(turned.image.get(1, 1), 100);
    assert_eq!(turned.truth.lines[0].rect, Rect::new(1.0, 0.0, 2.0, 1.0));
}

#[test]
fn four_quarter_turns_are_the_identity() {
    let page = page_with_box(7, 5, Rect::new(1.0, 1.0, 4.0, 3.0));
    let turned = rotate(&page, 360.0 + 90.0 * 4.0);
    assert_eq!(turned.image, page.image);
    assert_eq!(turned.truth, page.truth);
    let back = rotate(&rotate(&page, 90.0), -90.0);
    assert_eq!(back.image, page.image);
}

#[test]
fn turning_by_minus_ninety_is_three_quarter_turns() {
    let page = page_with_box(7, 5, Rect::new(1.0, 1.0, 4.0, 3.0));
    let left = rotate(&page, -90.0);
    assert_eq!((left.image.width, left.image.height), (5, 7));
    assert_eq!(left.truth.lines[0].rect, Rect::new(1.0, 3.0, 3.0, 6.0));
}

#[test]
fn small_rotation_keeps_ink_inside_the_moved_box() {
    let rect = Rect::new(100.0, 80.0, 300.0, 140.0);
    let page = page_with_box(400, 300, rect);
    for degrees in [-15.0, 0.5, 2.0, 15.0, 37.0] {
        let turned = rotate(&page, degrees);
        let moved = turned.truth.lines[0].rect;
        assert!(moved.x1 <= turned.image.width as f32 && moved.y1 <= turned.image.height as f32);
        let mut ink = 0;
        for y in 0..turned.image.height {
            for x in 0..turned.image.width {
                if turned.image.get(x, y) < 128 {
                    ink += 1;
                    let (fx, fy) = (x as f32, y as f32);
                    assert!(
                        fx >= moved.x0 - 2.0
                            && fx <= moved.x1 + 2.0
                            && fy >= moved.y0 - 2.0
                            && fy <= moved.y1 + 2.0
                    );
                }
            }
        }
        assert!(ink > 10_000);
    }
}

#[test]
fn rotation_expands_the_canvas() {
    let page = page_with_box(400, 300, Rect::new(10.0, 10.0, 20.0, 20.0));
    let turned = rotate(&page, 15.0);
    assert!(turned.image.width > 400 && turned.image.height > 300);
}

#[test]
fn downscale_keeps_a_flat_page_flat_and_scales_boxes() {
    let page = page_with_box(300, 600, Rect::new(30.0, 60.0, 150.0, 120.0));
    let small = downscale(&page, 100, 300);
    assert_eq!((small.image.width, small.image.height), (100, 200));
    assert_eq!(small.image.get(99, 199), 255);
    assert_eq!(small.image.get(20, 30), 0);
    assert_eq!(small.truth.lines[0].rect, Rect::new(10.0, 20.0, 50.0, 40.0));
}

#[test]
fn downscale_averages_the_area() {
    let mut page = page_with_box(4, 4, Rect::new(0.0, 0.0, 1.0, 1.0));
    page.image.set(1, 0, 255);
    let small = downscale(&page, 150, 300);
    assert_eq!((small.image.width, small.image.height), (2, 2));
    assert_eq!(small.image.get(0, 0), 191);
}

#[test]
fn rotation_and_downscale_move_character_boxes_like_line_boxes() {
    let page = page_with_box(200, 120, Rect::new(40.0, 30.0, 90.0, 60.0));
    for turned in [
        rotate(&page, 2.0),
        rotate(&page, 90.0),
        downscale(&page, 150, 300),
    ] {
        assert_eq!(turned.truth.chars[0].rect, turned.truth.lines[0].rect);
    }
}
