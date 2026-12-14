use super::*;

#[test]
fn every_grid_is_sorted_and_inside_the_range_the_file_accepts() {
    for grid in [
        &REJECTS[..],
        &EDGES,
        &INNER_GAPS,
        &WIDES,
        &JUNKS,
        &LAMBDAS,
        &SPACE_GAINS,
    ] {
        assert!(grid.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(grid.iter().all(|&value| value <= 1 << 20));
    }
}

fn eval_pages() -> Vec<(String, corpus::Page, u32, i32)> {
    let names = [
        "en-report",
        "ko-minutes",
        "en-report",
        "zh-hans-notice",
        "en-report",
        "en-report",
    ];
    names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let case = corpus::cases()
                .into_iter()
                .find(|case| case.page == *name && case.profile.name == "clean")
                .unwrap();
            let page = case.load_clean(&corpus::pages_dir()).unwrap();
            (format!("{name}-{index}"), page, 300, 0)
        })
        .collect()
}

fn decoded(threads: usize) -> Vec<String> {
    let templates = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ocrleaf/data/templates.bin"),
    )
    .unwrap();
    let bigrams = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ocrleaf/data/bigram.bin"),
    )
    .unwrap();
    let mut pages = score_pages(&templates, &bigrams, eval_pages(), threads).unwrap();
    let mut probe = DecodeProbe::new(&templates, &bigrams).unwrap();
    let params = DecodeParams::default();
    pages
        .iter_mut()
        .map(|page| probe.decode(&mut page.scored, params, true))
        .collect()
}

#[test]
fn scoring_pages_on_one_thread_or_four_gives_the_same_pages() {
    let one = decoded(1);
    let four = decoded(4);
    assert_eq!(one, four);
    assert_eq!(one[0], one[2]);
    assert_eq!(one[0], one[5]);
    assert!(one[0].chars().count() > 1000);
}
