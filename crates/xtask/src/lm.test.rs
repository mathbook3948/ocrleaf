use super::*;

#[test]
fn a_language_with_one_corpus_gets_the_whole_mass() {
    let weights = weights(&[(Lang::English, 1000), (Lang::Japanese, 10)]);
    assert_eq!(weights, [MASS / 1000.0, MASS / 10.0]);
}

#[test]
fn the_corpora_of_one_language_share_its_mass_equally_whatever_their_sizes() {
    let sizes = [
        (Lang::Korean, 4000),
        (Lang::English, 500),
        (Lang::Korean, 100),
    ];
    let masses: Vec<f64> = weights(&sizes)
        .iter()
        .zip(&sizes)
        .map(|(weight, &(_, chars))| weight * chars as f64)
        .collect();
    assert_eq!(masses, [MASS / 2.0, MASS, MASS / 2.0]);
}
