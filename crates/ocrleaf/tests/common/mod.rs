#![allow(dead_code, reason = "each test crate uses a part of these helpers")]

use corpus::GrayImage;
use corpus::Page;
use corpus::Rect;
use corpus::cases;
use corpus::char_error_rate;
use corpus::pages_dir;
use ocrleaf::Options;
use ocrleaf::Text;
use ocrleaf::read_gray;

pub struct Label {
    pub crop: GrayImage,
    pub text: String,
}

pub struct Placed {
    pub rect: Rect,
    pub text: String,
}

pub fn page(name: &str) -> Page {
    let case = cases()
        .into_iter()
        .find(|case| case.page == name && case.profile.name == "clean")
        .unwrap();
    case.load_clean(&pages_dir()).unwrap()
}

pub fn crop(page: &Page, rect: &Rect, margin: usize) -> GrayImage {
    let x0 = (rect.x0 as usize).saturating_sub(margin);
    let y0 = (rect.y0 as usize).saturating_sub(margin);
    let x1 = (rect.x1 as usize + margin).min(page.image.width);
    let y1 = (rect.y1 as usize + margin).min(page.image.height);
    let mut cut = GrayImage::filled(x1 - x0, y1 - y0, 255);
    for y in y0..y1 {
        for x in x0..x1 {
            cut.set(x - x0, y - y0, page.image.get(x, y));
        }
    }
    cut
}

pub fn line_label(name: &str, text: &str) -> Label {
    let source = page(name);
    let line = source
        .truth
        .lines
        .iter()
        .find(|line| line.text == text)
        .unwrap();
    Label {
        crop: crop(&source, &line.rect, 3),
        text: text.to_string(),
    }
}

pub fn char_label(name: &str, wanted: char) -> Label {
    let source = page(name);
    let found = source
        .truth
        .chars
        .iter()
        .find(|found| found.ch == wanted)
        .unwrap();
    Label {
        crop: crop(&source, &found.rect, 3),
        text: wanted.to_string(),
    }
}

pub fn read(image: &GrayImage) -> Text {
    read_gray(
        image.width,
        image.height,
        Some(300),
        &image.pixels,
        &Options::default(),
    )
    .unwrap()
}

pub fn inside(bounds: &ocrleaf::Rect, rect: &Rect, slack: f32) -> bool {
    let (cx, cy) = ((bounds.x0 + bounds.x1) / 2.0, (bounds.y0 + bounds.y1) / 2.0);
    cx >= rect.x0 - slack && cx <= rect.x1 + slack && cy >= rect.y0 - slack && cy <= rect.y1 + slack
}

pub struct Report {
    pub strays: Vec<String>,
    pub misread: Vec<String>,
    pub lost: Vec<String>,
}

pub fn bare(text: &str) -> &str {
    text.trim_matches(|c: char| !c.is_alphanumeric())
}

pub fn report(text: &Text, placed: &[Placed]) -> Report {
    let mut report = Report {
        strays: Vec::new(),
        misread: Vec::new(),
        lost: Vec::new(),
    };
    for line in &text.lines {
        if !placed.iter().any(|p| inside(&line.bounds, &p.rect, 12.0)) {
            report.strays.push(line.text.clone());
        }
    }
    for label in placed {
        let found: Vec<&str> = text
            .lines
            .iter()
            .filter(|line| inside(&line.bounds, &label.rect, 12.0))
            .map(|line| line.text.as_str())
            .collect();
        if found.is_empty() {
            report.lost.push(format!(
                "{} at {:?}",
                label.text,
                (label.rect.x0, label.rect.y0)
            ));
        } else if char_error_rate(&label.text, bare(&found.join(" "))) > 0.2 {
            report
                .misread
                .push(format!("{} -> {}", label.text, found.join(" ")));
        }
    }
    report
}
