mod common;

use common::Placed;
use common::line_label;
use common::read;
use common::report;
use corpus::Artwork;
use corpus::GrayImage;
use corpus::Rect;
use corpus::SplitMix64;

const GROUND: u8 = 200;
const SIZES: [i32; 7] = [5, 8, 12, 18, 26, 38, 55];
const LEVELS: [u8; 3] = [20, 60, 100];

fn between(rng: &mut SplitMix64, low: i32, high: i32) -> i32 {
    low + rng.below((high - low).max(1) as u32) as i32
}

fn scribble(art: &mut Artwork, rng: &mut SplitMix64, area: (i32, i32, i32, i32), strokes: usize) {
    for _ in 0..strokes {
        let (cx, cy) = (between(rng, area.0, area.2), between(rng, area.1, area.3));
        let size = SIZES[rng.below(SIZES.len() as u32) as usize];
        let width = between(rng, 1, 4);
        let level = LEVELS[rng.below(LEVELS.len() as u32) as usize];
        match rng.below(3) {
            0 => {
                let mut angle = rng.below(628) as f32 / 100.0;
                let mut at = (cx as f32, cy as f32);
                for _ in 0..between(rng, 2, 5) {
                    angle += (rng.below(300) as f32 - 150.0) / 100.0;
                    let reach = size as f32 * (40 + rng.below(60)) as f32 / 100.0;
                    let next = (at.0 + reach * angle.cos(), at.1 + reach * angle.sin());
                    art.stroke(
                        (at.0 as i32, at.1 as i32),
                        (next.0 as i32, next.1 as i32),
                        width,
                        level,
                    );
                    at = next;
                }
            }
            1 => {
                let radii = (
                    size as f32 * (50 + rng.below(70)) as f32 / 200.0,
                    size as f32 * (50 + rng.below(70)) as f32 / 200.0,
                );
                let ring: Vec<(i32, i32)> = (0..=14)
                    .map(|step| {
                        let turn = step as f32 * std::f32::consts::TAU / 14.0;
                        (
                            cx + (radii.0 * turn.cos()) as i32,
                            cy + (radii.1 * turn.sin()) as i32,
                        )
                    })
                    .collect();
                for pair in ring.windows(2) {
                    art.stroke(pair[0], pair[1], width, level);
                }
            }
            _ => {
                let to = (
                    cx + between(rng, -size, size),
                    cy + between(rng, -size, size),
                );
                art.stroke((cx, cy), to, width, level);
            }
        }
    }
}

fn gravel(seed: u64, side: i32) -> Artwork {
    let mut art = Artwork::blank(side as usize, side as usize, seed);
    art.image = GrayImage::filled(side as usize, side as usize, GROUND);
    let mut rng = SplitMix64::new(seed ^ 0x5eed);
    scribble(&mut art, &mut rng, (0, 0, side, side), 1400);
    art
}

fn read_at(image: &GrayImage, dpi: u32) -> ocrleaf::Text {
    ocrleaf::read_gray(
        image.width,
        image.height,
        Some(dpi),
        &image.pixels,
        &ocrleaf::Options::default(),
    )
    .unwrap()
}

fn text_of(lines: &ocrleaf::Text) -> Vec<String> {
    lines.lines.iter().map(|line| line.text.clone()).collect()
}

#[test]
fn a_textured_region_without_text_gives_no_words() {
    let seeds = 1..=30u64;
    let mut strays = Vec::new();
    for seed in seeds.clone() {
        let art = gravel(seed, 620);
        strays.extend(text_of(&read_at(&art.image, 150)));
    }
    println!("strays {strays:?}");
    assert!(strays.len() <= 3, "strays {strays:?}");
}

#[test]
fn a_textured_region_beside_a_paragraph_leaves_the_paragraph_alone() {
    let lines = [
        "Date:",
        "Site leads, Inventory, Dispatch",
        "Tuesday, 9 June 2026",
        "From:",
    ];
    let mut art = Artwork::blank(2000, 1100, 9);
    let mut placed = Vec::new();
    for (row, text) in lines.iter().enumerate() {
        let label = line_label("en-memo", text);
        let corner = (150, 100 + row as i32 * 90);
        art.paste(&label.crop, corner, 6);
        placed.push(Placed {
            rect: Rect::new(
                corner.0 as f32,
                corner.1 as f32,
                (corner.0 as usize + label.crop.width) as f32,
                (corner.1 as usize + label.crop.height) as f32,
            ),
            text: label.text.clone(),
        });
    }
    let mut rng = SplitMix64::new(77);
    let area = (150, 500, 1850, 1050);
    for y in area.1..area.3 {
        for x in area.0..area.2 {
            art.image.set(x as usize, y as usize, GROUND);
        }
    }
    scribble(&mut art, &mut rng, area, 6000);
    let found = report(&read(&art.image), &placed);
    assert!(found.lost.is_empty(), "lost {:?}", found.lost);
    assert!(found.misread.is_empty(), "misread {:?}", found.misread);
    assert!(found.strays.len() <= 2, "strays {:?}", found.strays);
}

#[test]
fn a_short_caption_under_a_textured_region_is_kept() {
    for text in ["From:", "Date:"] {
        let mut art = Artwork::blank(2000, 1100, 9);
        let mut rng = SplitMix64::new(77);
        let area = (150, 100, 1850, 750);
        for y in area.1..area.3 {
            for x in area.0..area.2 {
                art.image.set(x as usize, y as usize, GROUND);
            }
        }
        scribble(&mut art, &mut rng, area, 6000);
        let label = line_label("en-memo", text);
        let corner = (150, area.3 + 40);
        art.paste(&label.crop, corner, 6);
        let placed = [Placed {
            rect: Rect::new(
                corner.0 as f32,
                corner.1 as f32,
                (corner.0 as usize + label.crop.width) as f32,
                (corner.1 as usize + label.crop.height) as f32,
            ),
            text: label.text.clone(),
        }];
        let found = report(&read(&art.image), &placed);
        assert!(found.lost.is_empty(), "{text}: lost {:?}", found.lost);
        assert!(
            found.misread.is_empty(),
            "{text}: misread {:?}",
            found.misread
        );
    }
}

fn column_chart(art: &mut Artwork, rng: &mut SplitMix64, corner: (i32, i32), thickness: i32) {
    for bar in 0..8 {
        let left = corner.0 + bar * 95;
        let height = between(rng, 30, 70);
        for y in corner.1 - height..corner.1 {
            for x in left..left + thickness {
                art.image.set(x as usize, y as usize, 110);
            }
        }
    }
}

fn row_chart(art: &mut Artwork, rng: &mut SplitMix64, corner: (i32, i32), thickness: i32) {
    for bar in 0..8 {
        let top = corner.1 + bar * 40;
        let length = between(rng, 60, 300);
        for y in top..top + thickness {
            for x in corner.0..corner.0 + length {
                art.image.set(x as usize, y as usize, 110);
            }
        }
    }
}

fn labelled_chart(thickness: i32, rows: bool, seed: u64) -> (GrayImage, Vec<Placed>) {
    let mut art = Artwork::blank(1000, 700, seed);
    let mut rng = SplitMix64::new(seed);
    let title = line_label("en-memo", "Tuesday, 9 June 2026");
    art.paste(&title.crop, (60, 40), 6);
    let mut placed = vec![Placed {
        rect: Rect::new(
            60.0,
            40.0,
            (60 + title.crop.width) as f32,
            (40 + title.crop.height) as f32,
        ),
        text: title.text.clone(),
    }];
    if rows {
        row_chart(&mut art, &mut rng, (100, 200), thickness);
    } else {
        column_chart(&mut art, &mut rng, (100, 400), thickness);
        for (index, text) in ["Date:", "From:"].iter().enumerate() {
            let label = line_label("en-memo", text);
            let corner = (100 + index as i32 * 300, 430);
            art.paste(&label.crop, corner, 6);
            placed.push(Placed {
                rect: Rect::new(
                    corner.0 as f32,
                    corner.1 as f32,
                    (corner.0 as usize + label.crop.width) as f32,
                    (corner.1 as usize + label.crop.height) as f32,
                ),
                text: label.text.clone(),
            });
        }
    }
    (art.image, placed)
}

#[test]
fn thin_vertical_bars_on_a_common_baseline_are_not_read_as_strokes() {
    for (thickness, seed) in [(5, 1), (8, 2), (11, 3)] {
        let (image, placed) = labelled_chart(thickness, false, seed);
        let found = report(&read(&image), &placed);
        assert!(found.strays.is_empty(), "{thickness}: {:?}", found.strays);
        assert!(found.lost.is_empty(), "{thickness}: {:?}", found.lost);
    }
}

#[test]
fn horizontal_bars_from_a_common_edge_are_not_read_as_glyphs() {
    for (thickness, seed) in [(8, 4), (12, 5)] {
        let (image, placed) = labelled_chart(thickness, true, seed);
        let found = report(&read(&image), &placed);
        assert!(found.strays.is_empty(), "{thickness}: {:?}", found.strays);
        assert!(found.lost.is_empty(), "{thickness}: {:?}", found.lost);
    }
}
