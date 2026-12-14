use super::*;

fn pools_of(text: &str) -> Pools {
    let classes: Vec<char> = {
        let mut all: Vec<char> = text.chars().collect();
        all.sort();
        all.dedup();
        all
    };
    pools(&classes, &|_| true)
}

fn korean_pools() -> Pools {
    let syllables: String = ('\u{AC00}'..='\u{AC80}').collect();
    let ascii = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789,.;:()-/%!?";
    pools_of(&format!("{syllables}{ascii}"))
}

#[test]
fn pools_keep_only_characters_with_a_class_and_a_glyph() {
    let classes = ['1', 'a', 'b', '가'];
    let found = pools(&classes, &|c| c != 'b');
    assert_eq!(found.latin, vec!['a']);
    assert_eq!(found.hangul, vec!['가']);
    assert_eq!(found.digits, vec!['1']);
    assert!(found.hanzi.is_empty() && found.kana.is_empty());
}

#[test]
fn the_text_is_deterministic_and_uses_only_pool_characters() {
    let pools = korean_pools();
    let first = text(&pools, &mut SplitMix64::new(7), 300);
    let second = text(&pools, &mut SplitMix64::new(7), 300);
    assert_eq!(first, second);
    assert_ne!(first, text(&pools, &mut SplitMix64::new(8), 300));
    let allowed: Vec<char> = pools
        .hangul
        .iter()
        .chain(&pools.latin)
        .chain(&pools.digits)
        .chain(&pools.ascii_punct)
        .copied()
        .chain([' '])
        .collect();
    assert!(first.chars().all(|c| allowed.contains(&c)));
    assert!(first.chars().filter(|&c| c != ' ').count() >= 300);
}

#[test]
fn a_latin_font_gets_words_and_no_cjk() {
    let pools = pools_of("abcdefghijklmnopqrstuvwxyz0123456789.,");
    let body = text(&pools, &mut SplitMix64::new(3), 200);
    assert!(body.contains(' '));
    assert!(body.is_ascii());
}

#[test]
fn no_usable_characters_give_an_empty_text() {
    assert_eq!(text(&Pools::default(), &mut SplitMix64::new(1), 50), "");
}

#[test]
fn the_search_finds_the_best_grid_point_and_is_repeatable() {
    let target = Params {
        height_weight: 45,
        offset_weight: 10,
        width_weight: 20,
        tolerance_milli: 160,
        rare_penalty: 320,
        em_start_percent: 90,
        em_step_percent: 8,
        candidates: 3,
    };
    let distance = |p: Params| -> u64 {
        let pairs = [
            (p.height_weight, target.height_weight),
            (p.offset_weight, target.offset_weight),
            (p.width_weight, target.width_weight),
            (p.tolerance_milli, target.tolerance_milli),
            (p.rare_penalty, target.rare_penalty),
            (p.em_start_percent, target.em_start_percent),
            (p.em_step_percent, target.em_step_percent),
            (p.candidates, target.candidates),
        ];
        pairs
            .iter()
            .map(|&(a, b)| u64::from(a.abs_diff(b)))
            .sum::<u64>()
    };
    let mut score = |p: Params| 100_000 - distance(p);
    let found = coordinate_search(Params::default(), &mut score);
    assert_eq!(found, target);
    assert_eq!(coordinate_search(Params::default(), &mut score), found);
}

#[test]
fn a_flat_objective_keeps_the_starting_point() {
    let mut calls = 0;
    let found = coordinate_search(Params::default(), &mut |_| {
        calls += 1;
        5
    });
    assert_eq!(found, Params::default());
    assert!(calls > 1);
}

#[test]
fn every_grid_contains_a_positive_divisor_only_where_one_is_needed() {
    assert!(TOLERANCES.iter().all(|&v| v > 0));
    assert!(EM_STEPS.iter().all(|&v| v > 0));
    assert!(CANDIDATES.iter().all(|&v| v > 0));
}

fn blank_page() -> Page {
    Page {
        image: corpus::GrayImage::filled(40, 30, 255),
        truth: corpus::Truth::default(),
    }
}

#[test]
fn an_unknown_profile_is_refused() {
    let error = degrade(&blank_page(), "scna", 1).unwrap_err();
    assert!(error.contains("scna"), "{error}");
}

#[test]
fn every_listed_profile_degrades_and_reports_its_skew_and_dpi() {
    for profile in PROFILES {
        let (page, _, dpi) = degrade(&blank_page(), profile.name, 3).unwrap();
        assert!(page.image.width > 0 && dpi > 0, "{}", profile.name);
    }
    assert_eq!(degrade(&blank_page(), "clean", 3).unwrap().2, DPI);
}
