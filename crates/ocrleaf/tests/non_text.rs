use corpus::Artwork;
use corpus::GrayImage;
use corpus::Page;
use corpus::Rect;
use corpus::cases;
use corpus::char_error_rate;
use corpus::pages_dir;
use ocrleaf::Options;
use ocrleaf::Text;
use ocrleaf::read_gray;

struct Label {
    crop: GrayImage,
    text: String,
}

struct Placed {
    rect: Rect,
    text: String,
}

fn page(name: &str) -> Page {
    let case = cases()
        .into_iter()
        .find(|case| case.page == name && case.profile.name == "clean")
        .unwrap();
    case.load_clean(&pages_dir()).unwrap()
}

fn crop(page: &Page, rect: &Rect, margin: usize) -> GrayImage {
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

fn line_label(name: &str, text: &str) -> Label {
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

fn char_label(name: &str, wanted: char) -> Label {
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

fn labels() -> Vec<Label> {
    vec![
        line_label("en-memo", "Date:"),
        line_label("en-memo", "Site leads, Inventory, Dispatch"),
        line_label("en-memo", "Tuesday, 9 June 2026"),
        line_label("en-memo", "From:"),
        line_label("ko-tables", "과제명"),
        line_label("ko-tables", "김민준"),
        line_label("ko-tables", "6월 30일"),
        line_label("ja-plan", "町内清掃活動のご案内"),
        line_label("ja-plan", "当日の流れ"),
        line_label("ko-invoice", "3"),
        line_label("ko-invoice", "4"),
        char_label("ja-plan", '町'),
        char_label("zh-hans-notice", '关'),
    ]
}

fn place_labels(art: &mut Artwork, labels: &[Label], avoid: &[Rect]) -> Vec<Placed> {
    let mut placed: Vec<Placed> = Vec::new();
    for label in labels {
        let (width, height) = (label.crop.width as i32, label.crop.height as i32);
        let spot = loop {
            let spot = art.place(width + 40, height + 40);
            let apart = |other: &Rect| {
                other.x1 + 80.0 < spot.x0
                    || spot.x1 + 80.0 < other.x0
                    || other.y1 + 80.0 < spot.y0
                    || spot.y1 + 80.0 < other.y0
            };
            let clear = avoid.iter().all(apart) && placed.iter().all(|other| apart(&other.rect));
            if clear {
                break spot;
            }
        };
        let corner = (spot.x0 as i32 + 20, spot.y0 as i32 + 20);
        art.paste(&label.crop, corner, 24);
        placed.push(Placed {
            rect: Rect::new(
                corner.0 as f32,
                corner.1 as f32,
                (corner.0 + width) as f32,
                (corner.1 + height) as f32,
            ),
            text: label.text.clone(),
        });
    }
    placed
}

fn read(image: &GrayImage) -> Text {
    read_gray(
        image.width,
        image.height,
        Some(300),
        &image.pixels,
        &Options::default(),
    )
    .unwrap()
}

fn inside(bounds: &ocrleaf::Rect, rect: &Rect, slack: f32) -> bool {
    let (cx, cy) = ((bounds.x0 + bounds.x1) / 2.0, (bounds.y0 + bounds.y1) / 2.0);
    cx >= rect.x0 - slack && cx <= rect.x1 + slack && cy >= rect.y0 - slack && cy <= rect.y1 + slack
}

struct Report {
    strays: Vec<String>,
    misread: Vec<String>,
    lost: Vec<String>,
}

fn bare(text: &str) -> &str {
    text.trim_matches(|c: char| !c.is_alphanumeric())
}

fn report(text: &Text, placed: &[Placed]) -> Report {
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

fn map_with_labels(seed: u64) -> (GrayImage, Vec<Placed>) {
    let mut art = Artwork::blank(2000, 1500, seed);
    art.lake((600, 500), (200, 90));
    art.lake((1500, 1100), (160, 120));
    art.hatch((900, 200, 1200, 420), 14, 4);
    art.contours(45);
    art.roads(14);
    art.marks(200);
    art.logo((80, 1150), 240);
    art.halftone((1550, 80), 260);
    let reserved = [
        Rect::new(80.0, 1150.0, 320.0, 1400.0),
        Rect::new(1550.0, 80.0, 1810.0, 340.0),
        Rect::new(900.0, 200.0, 1200.0, 420.0),
        Rect::new(400.0, 410.0, 800.0, 590.0),
        Rect::new(1340.0, 980.0, 1660.0, 1220.0),
    ];
    let placed = place_labels(&mut art, &labels(), &reserved);
    (art.image, placed)
}

#[test]
fn a_map_keeps_its_labels_and_drops_its_linework() {
    let (mut labels_total, mut found, mut strays, maps) = (0usize, 0usize, 0usize, 12u64);
    for seed in 1..=maps {
        let (image, placed) = map_with_labels(seed);
        let found_here = report(&read(&image), &placed);
        labels_total += placed.len();
        found += placed.len() - found_here.lost.len() - found_here.misread.len();
        strays += found_here.strays.len();
    }
    println!("labels {labels_total} read {found} strays {strays} over {maps} maps");
    assert!(
        found * 100 >= labels_total * 85,
        "read {found} of {labels_total}"
    );
    assert!(strays <= 2 * maps as usize, "{strays} strays");
}

#[test]
fn a_page_with_a_logo_and_a_chart_reads_as_it_does_without_them() {
    let source = page("en-memo");
    let limit = 1000;
    let region: Vec<&corpus::TruthLine> = source
        .truth
        .lines
        .iter()
        .filter(|line| line.rect.y1 < limit as f32)
        .collect();
    let mut plain = Artwork::blank(source.image.width, 1900, 5);
    for y in 0..limit {
        for x in 0..source.image.width {
            plain.image.set(x, y, source.image.get(x, y));
        }
    }
    let alone = read(&plain.image);
    let mut art = plain.clone();
    art.logo((1700, 40), 260);
    art.chart((300, 1150, 1700, 1700));
    art.halftone((1800, 1100), 360);
    art.lake((2100, 1700), (150, 90));
    let axis = [
        line_label("ko-invoice", "1"),
        line_label("ko-invoice", "2"),
        line_label("ko-invoice", "3"),
        line_label("ko-invoice", "4"),
        line_label("en-memo", "Date:"),
        line_label("ko-tables", "상태"),
    ];
    let mut placed = Vec::new();
    for (index, label) in axis.iter().enumerate() {
        let corner = (170, 1180 + index as i32 * 80);
        art.paste(&label.crop, corner, 24);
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
    let text = read(&art.image);
    let above: Vec<String> = text
        .lines
        .iter()
        .filter(|line| line.bounds.y1 < limit as f32)
        .map(|line| line.text.clone())
        .collect();
    let before: Vec<String> = alone.lines.iter().map(|line| line.text.clone()).collect();
    assert_eq!(region.len(), before.len());
    assert_eq!(above, before);
    let below = Text::clone(&text);
    let report = report(&Text::clone(&below), &placed);
    let strays: Vec<&String> = report
        .strays
        .iter()
        .filter(|stray| !before.contains(stray))
        .collect();
    assert!(strays.is_empty(), "strays {strays:?}");
    assert!(report.lost.is_empty(), "lost {:?}", report.lost);
}

#[test]
#[ignore = "prints the labels kept and the strays over many seeds, run by hand"]
fn map_statistics() {
    let (mut labels_total, mut found, mut strays, mut misread) = (0, 0, 0, 0);
    for seed in 1..=24 {
        let (image, placed) = map_with_labels(seed);
        let report = report(&read(&image), &placed);
        labels_total += placed.len();
        found += placed.len() - report.lost.len();
        strays += report.strays.len();
        misread += report.misread.len();
        println!(
            "seed {seed}: strays {:?} lost {:?} misread {:?}",
            report.strays, report.lost, report.misread
        );
    }
    println!("labels {labels_total} found {found} misread {misread} strays {strays}");
}
