use std::sync::Mutex;

use corpus::{PAGES, Page, cases, char_error_rate, line_recall, pages_dir, word_accuracy};

fn load(name: &str) -> Page {
    let case = cases().into_iter().find(|case| case.page == name).unwrap();
    case.load_clean(&pages_dir()).unwrap()
}

#[test]
fn every_case_builds_with_boxes_inside_the_image() {
    let pages = Mutex::new(PAGES.iter());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some(page) = { pages.lock().unwrap().next() } {
                    every_case_of_a_page_builds(page);
                }
            });
        }
    });
}

fn every_case_of_a_page_builds(page: &str) {
    let clean = load(page);
    assert!(!clean.truth.lines.is_empty(), "{page} has no truth");
    for case in cases().into_iter().filter(|case| case.page == page) {
        let built = case.build(&clean);
        let (width, height) = (built.image.width as f32, built.image.height as f32);
        assert_eq!(built.truth.lines.len(), clean.truth.lines.len());
        for line in &built.truth.lines {
            let rect = line.rect;
            assert!(
                rect.x0 >= 0.0 && rect.y0 >= 0.0 && rect.x1 <= width && rect.y1 <= height,
                "{} has a box outside the image",
                case.name()
            );
            assert!(rect.area() > 0.0, "{} has an empty box", case.name());
        }
    }
}

#[test]
fn truth_scores_perfectly_against_itself() {
    for page in PAGES {
        let truth = load(page).truth;
        let text = truth.text();
        assert_eq!(char_error_rate(&text, &text), 0.0);
        assert_eq!(word_accuracy(&text, &text), 1.0);
        assert_eq!(line_recall(&truth.rects(), &truth.rects()), 1.0);
    }
}

#[test]
fn clean_pages_hold_ink_where_the_truth_says() {
    for page in PAGES {
        let clean = load(page);
        for line in &clean.truth.lines {
            let rect = line.rect;
            let dark = (rect.y0 as usize..rect.y1 as usize)
                .flat_map(|y| (rect.x0 as usize..rect.x1 as usize).map(move |x| (x, y)))
                .any(|(x, y)| clean.image.get(x, y) < 128);
            assert!(dark, "{page}: no ink in {:?}", line.text);
        }
    }
}

#[test]
fn every_character_row_names_its_character_inside_its_line() {
    for page in PAGES {
        let clean = load(page);
        let spaces: usize = clean
            .truth
            .lines
            .iter()
            .map(|line| line.text.chars().filter(|c| c.is_whitespace()).count())
            .sum();
        let letters: usize = clean
            .truth
            .lines
            .iter()
            .map(|line| line.text.chars().count())
            .sum();
        assert_eq!(clean.truth.chars.len(), letters - spaces, "{page}");
        for glyph in &clean.truth.chars {
            let line = &clean.truth.lines[glyph.line];
            assert_eq!(line.text.chars().nth(glyph.index), Some(glyph.ch), "{page}");
            let (outer, inner) = (line.rect, glyph.rect);
            assert!(
                inner.x0 >= outer.x0
                    && inner.y0 >= outer.y0
                    && inner.x1 <= outer.x1
                    && inner.y1 <= outer.y1,
                "{page}: {:?} sticks out of its line",
                glyph.ch
            );
        }
    }
}

#[test]
fn degraded_character_boxes_stay_inside_the_image() {
    let clean = load("ko-mixed");
    for case in cases().into_iter().filter(|case| case.page == "ko-mixed") {
        let built = case.build(&clean);
        assert_eq!(built.truth.chars.len(), clean.truth.chars.len());
        for glyph in &built.truth.chars {
            let rect = glyph.rect;
            assert!(
                rect.x0 >= 0.0
                    && rect.y0 >= 0.0
                    && rect.x1 <= built.image.width as f32
                    && rect.y1 <= built.image.height as f32,
                "{}",
                case.name()
            );
        }
    }
}
