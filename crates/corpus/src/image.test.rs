use super::*;

#[test]
fn set_then_get_round_trips() {
    let mut image = GrayImage::filled(3, 2, 255);
    image.set(2, 1, 7);
    assert_eq!(image.get(2, 1), 7);
    assert_eq!(image.get(0, 0), 255);
    assert_eq!(image.pixels.len(), 6);
}
