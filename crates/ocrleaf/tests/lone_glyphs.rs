mod common;

use common::Label;
use common::Placed;
use common::Report;
use common::char_label;
use common::crop;
use common::line_label;
use common::page;
use common::read;
use common::report;
use corpus::GrayImage;
use corpus::Page;
use corpus::Rect;

const WIDTH: usize = 2480;
const HEIGHT: usize = 1754;
const PARAGRAPH: [&str; 3] = [
    "As agreed on 2 June, phase 2 of the move starts on Monday 22",
    "June at 6:30 a.m. and should end by 5:00 p.m. on Wednesday 24",
    "June. About 1,240 pallet positions will change location, which is",
];
const FLAT_BARS: [&str; 3] = ["一", "二", "三"];

struct Sheet {
    image: GrayImage,
    placed: Vec<Placed>,
}

fn stamp(image: &mut GrayImage, crop: &GrayImage, at: (usize, usize)) -> Rect {
    for y in 0..crop.height {
        for x in 0..crop.width {
            let (px, py) = (at.0 + x, at.1 + y);
            if px < image.width && py < image.height {
                image.set(px, py, image.get(px, py).min(crop.get(x, y)));
            }
        }
    }
    Rect::new(
        at.0 as f32,
        at.1 as f32,
        (at.0 + crop.width) as f32,
        (at.1 + crop.height) as f32,
    )
}

fn sheet() -> Sheet {
    let mut image = GrayImage::filled(WIDTH, HEIGHT, 255);
    let mut placed = Vec::new();
    for (row, text) in PARAGRAPH.iter().enumerate() {
        let label = line_label("en-memo", text);
        let rect = stamp(&mut image, &label.crop, (150, 120 + row * 70));
        placed.push(Placed {
            rect,
            text: label.text,
        });
    }
    Sheet { image, placed }
}

fn put(sheet: &mut Sheet, label: &Label, at: (usize, usize)) -> Rect {
    let rect = stamp(&mut sheet.image, &label.crop, at);
    sheet.placed.push(Placed {
        rect,
        text: label.text.clone(),
    });
    rect
}

fn span(source: &Page, line: usize, from: usize, count: usize) -> Rect {
    let found: Vec<&corpus::TruthChar> = source
        .truth
        .chars
        .iter()
        .filter(|found| found.line == line && (from..from + count).contains(&found.index))
        .collect();
    found.iter().fold(found[0].rect, |held, found| {
        Rect::new(
            held.x0.min(found.rect.x0),
            held.y0.min(found.rect.y0),
            held.x1.max(found.rect.x1),
            held.y1.max(found.rect.y1),
        )
    })
}

fn part_of_line(name: &str, line_text: &str, inside: &str, from: usize, count: usize) -> Label {
    let source = page(name);
    let (number, line) = source
        .truth
        .lines
        .iter()
        .enumerate()
        .find(|(_, line)| line.text.contains(line_text))
        .unwrap();
    let start = line.text[..line.text.find(inside).unwrap()].chars().count() + from;
    Label {
        crop: crop(&source, &span(&source, number, start, count), 3),
        text: line.text.chars().skip(start).take(count).collect(),
    }
}

fn word_of(name: &str, word: &str) -> Label {
    part_of_line(name, word, word, 0, word.chars().count())
}

fn lone_glyphs() -> Vec<Label> {
    vec![
        char_label("ja-plan", '十'),
        char_label("ja-plan", '八'),
        char_label("ja-plan", '小'),
        char_label("zh-hans-forum", '人'),
        char_label("zh-hans-forum", '入'),
        char_label("zh-hans-notice", '工'),
        char_label("zh-hans-forum", '上'),
        char_label("zh-hans-forum", '下'),
        char_label("ja-plan", '一'),
        char_label("ja-notice", '二'),
        char_label("ja-notice", '三'),
        char_label("ko-letter", '나'),
    ]
}

fn ruled(sheet: &mut Sheet, cells: &[Label]) {
    let (left, top, width, height) = (300usize, 600usize, 380usize, 110usize);
    let rows = cells.len().div_ceil(4);
    for column in 0..=4 {
        for y in top..top + rows * height {
            for dx in 0..3 {
                sheet.image.set(left + column * width + dx, y, 0);
            }
        }
    }
    for row in 0..=rows {
        for x in left..=left + 4 * width + 2 {
            for dy in 0..3 {
                sheet.image.set(x, top + row * height + dy, 0);
            }
        }
    }
    for (index, cell) in cells.iter().enumerate() {
        let at = (
            left + (index % 4) * width + 60,
            top + (index / 4) * height + 30,
        );
        put(sheet, cell, at);
    }
}

fn table_cells() -> Vec<Label> {
    vec![
        word_of("ja-notice", "十八"),
        char_label("ja-plan", '小'),
        word_of("zh-hans-notice", "二十"),
        word_of("ja-schedule", "三十"),
        line_label("ko-invoice", "3"),
        line_label("ko-invoice", "4"),
        word_of("zh-hant-notice", "十二"),
        char_label("ko-letter", '나'),
    ]
}

fn box_around(sheet: &mut Sheet, rect: Rect, gap: f32, width: usize) {
    let (x0, y0) = ((rect.x0 - gap) as usize, (rect.y0 - gap) as usize);
    let (x1, y1) = ((rect.x1 + gap) as usize, (rect.y1 + gap) as usize);
    for step in 0..width {
        for x in x0..=x1 {
            sheet.image.set(x, y0 + step, 0);
            sheet.image.set(x, y1 - step, 0);
        }
        for y in y0..=y1 {
            sheet.image.set(x0 + step, y, 0);
            sheet.image.set(x1 - step, y, 0);
        }
    }
}

fn found_on(sheet: &Sheet) -> Report {
    report(&read(&sheet.image), &sheet.placed)
}

fn names(list: &[String]) -> Vec<&str> {
    list.iter()
        .map(|entry| entry.split(" at ").next().unwrap())
        .collect()
}

#[test]
fn lone_glyphs_without_a_hole_are_read() {
    let mut sheet = sheet();
    for (index, label) in lone_glyphs().iter().enumerate() {
        let at = (200 + (index % 6) * 380, 600 + (index / 6) * 330);
        put(&mut sheet, label, at);
    }
    let found = found_on(&sheet);
    let lost = names(&found.lost);
    assert!(
        lost.iter().all(|name| FLAT_BARS.contains(name)),
        "lost {lost:?}"
    );
    assert!(found.misread.is_empty(), "misread {:?}", found.misread);
    assert!(found.strays.is_empty(), "strays {:?}", found.strays);
}

#[test]
fn cells_of_glyphs_without_a_hole_are_read_in_a_ruled_table() {
    let mut sheet = sheet();
    ruled(&mut sheet, &table_cells());
    let found = found_on(&sheet);
    assert!(found.lost.is_empty(), "lost {:?}", found.lost);
    assert!(found.misread.is_empty(), "misread {:?}", found.misread);
    assert!(found.strays.is_empty(), "strays {:?}", found.strays);
}

#[test]
fn an_isolated_word_of_l_and_i_is_read() {
    let mut sheet = sheet();
    put(
        &mut sheet,
        &part_of_line("en-report", " will ", " will ", 2, 3),
        (400, 700),
    );
    let found = found_on(&sheet);
    assert!(found.lost.is_empty(), "lost {:?}", found.lost);
    assert!(found.misread.is_empty(), "misread {:?}", found.misread);
    assert!(found.strays.is_empty(), "strays {:?}", found.strays);
}

#[test]
fn a_word_in_a_box_set_apart_from_it_is_read() {
    let mut sheet = sheet();
    let label = word_of("en-memo", "Inventory");
    let rect = put(&mut sheet, &label, (400, 700));
    box_around(&mut sheet, rect, 8.0, 3);
    let found = found_on(&sheet);
    assert!(found.lost.is_empty(), "lost {:?}", found.lost);
    assert!(found.misread.is_empty(), "misread {:?}", found.misread);
}
