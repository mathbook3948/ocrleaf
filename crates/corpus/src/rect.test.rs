use super::*;

#[test]
fn iou_of_identical_boxes_is_one() {
    let rect = Rect::new(0.0, 0.0, 10.0, 4.0);
    assert_eq!(rect.iou(&rect), 1.0);
}

#[test]
fn iou_of_half_overlap_is_one_third() {
    let a = Rect::new(0.0, 0.0, 10.0, 10.0);
    let b = Rect::new(5.0, 0.0, 15.0, 10.0);
    assert!((a.iou(&b) - 1.0 / 3.0).abs() < 1e-6);
}

#[test]
fn iou_of_disjoint_boxes_is_zero() {
    let a = Rect::new(0.0, 0.0, 1.0, 1.0);
    let b = Rect::new(2.0, 2.0, 3.0, 3.0);
    assert_eq!(a.iou(&b), 0.0);
}

#[test]
fn bounding_covers_all_points() {
    let rect = Rect::bounding(&[(1.0, 5.0), (-2.0, 3.0), (4.0, 9.0)]).unwrap();
    assert_eq!(rect, Rect::new(-2.0, 3.0, 4.0, 9.0));
    assert_eq!(Rect::bounding(&[]), None);
}

#[test]
fn clamped_stays_inside() {
    let rect = Rect::new(-3.0, 2.0, 12.0, 5.0).clamped(10.0, 4.0);
    assert_eq!(rect, Rect::new(0.0, 2.0, 10.0, 4.0));
}
