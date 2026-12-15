use super::*;

fn ink_count(art: &Artwork) -> usize {
    art.image
        .pixels
        .iter()
        .filter(|&&level| level < 128)
        .count()
}

#[test]
fn the_same_seed_draws_the_same_picture() {
    let draw = |seed| {
        let mut art = Artwork::blank(400, 300, seed);
        art.contours(5);
        art.roads(3);
        art.marks(20);
        art.chart((20, 20, 380, 280));
        art
    };
    assert_eq!(draw(7).image, draw(7).image);
    assert_ne!(draw(7).image, draw(8).image);
}

#[test]
fn every_drawing_puts_ink_on_the_page_and_stays_inside_it() {
    let mut art = Artwork::blank(400, 300, 1);
    assert_eq!(ink_count(&art), 0);
    art.contours(4);
    let after_contours = ink_count(&art);
    assert!(after_contours > 0);
    art.roads(2);
    art.marks(10);
    art.hatch((10, 10, 150, 120), 14, 4);
    art.lake((300, 200), (60, 30));
    art.logo((-20, -20), 100);
    art.halftone((250, 20), 100);
    art.chart((20, 150, 220, 290));
    assert!(ink_count(&art) > after_contours);
}

#[test]
fn a_pasted_crop_clears_its_halo_first() {
    let mut art = Artwork::blank(100, 100, 1);
    art.stroke((0, 50), (99, 50), 3, 0);
    let crop = GrayImage::filled(10, 10, 100);
    art.paste(&crop, (40, 45), 4);
    assert_eq!(art.image.get(45, 50), 100);
    assert_eq!(art.image.get(37, 50), 255);
    assert_eq!(art.image.get(20, 50), 0);
}
