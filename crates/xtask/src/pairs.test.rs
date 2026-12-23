use super::*;

fn spread(font: usize, base: [f64; 2], seed: u64) -> Vec<Sample> {
    let mut rng = SplitMix64::new(seed);
    (0..40)
        .map(|_| {
            let loud = (rng.next_u64() % 201) as f64 - 100.0;
            let quiet = (rng.next_u64() % 11) as f64 - 5.0;
            Sample {
                font,
                values: vec![base[0] + loud, base[1] + quiet],
            }
        })
        .collect()
}

fn classes(fonts: usize) -> (Vec<Sample>, Vec<Sample>) {
    let mut first = Vec::new();
    let mut second = Vec::new();
    for font in 0..fonts {
        first.extend(spread(font, [0.0, 40.0], 2 * font as u64));
        second.extend(spread(font, [20.0, 0.0], 2 * font as u64 + 1));
    }
    (first, second)
}

#[test]
fn a_linear_system_is_solved() {
    let mut matrix = vec![4.0, 2.0, 2.0, 3.0];
    let mut rhs = vec![8.0, 7.0];
    assert!(solve(&mut matrix, 2, &mut rhs));
    assert!((rhs[0] - 1.25).abs() < 1e-9 && (rhs[1] - 1.5).abs() < 1e-9);
}

#[test]
fn a_pair_told_apart_by_a_quiet_axis_beats_the_nearest_mean_on_unseen_fonts() {
    let (first, second) = classes(4);
    let (pair_right, nearest_right) = held_out_wins(&first, &second, 4, 2);
    assert_eq!(pair_right, first.len() + second.len());
    assert!(
        nearest_right < pair_right * 3 / 4,
        "{nearest_right} of {pair_right}"
    );
}

#[test]
fn a_kept_pair_weighs_the_quiet_axis_and_peaks_at_the_stored_limit() {
    let (first, second) = classes(3);
    let pair = quantized(&first, &second, (5, 9), 2, (&[0.0, 40.0], &[20.0, 0.0])).unwrap();
    assert_eq!((pair.first, pair.second), (5, 9));
    assert_eq!(
        pair.weights.iter().map(|w| w.unsigned_abs()).max(),
        Some(WEIGHT_PEAK.unsigned_abs())
    );
    assert!(pair.weights[1].unsigned_abs() > pair.weights[0].unsigned_abs());
    let score = |values: &[f64]| -> f64 {
        pair.weights
            .iter()
            .zip(values)
            .map(|(&w, v)| f64::from(w) * v)
            .sum()
    };
    let threshold = f64::from(pair.threshold);
    assert!(first.iter().all(|sample| score(&sample.values) > threshold));
    assert!(
        second
            .iter()
            .all(|sample| score(&sample.values) <= threshold)
    );
}

#[test]
fn hangul_kana_han_and_cjk_symbols_are_in_scope_and_latin_is_not() {
    assert!(in_scope('통'));
    assert!(in_scope('く'));
    assert!(in_scope('\u{3008}'));
    assert!(in_scope('ー'));
    assert!(in_scope('語'));
    assert!(!in_scope('l'));
    assert!(!in_scope('1'));
    assert!(!in_scope('\u{25CB}'));
}

#[test]
fn a_kana_and_its_voiced_or_small_form_are_not_a_pair() {
    assert!(kana_variants('こ', 'ご'));
    assert!(kana_variants('は', 'ぱ'));
    assert!(kana_variants('つ', 'っ'));
    assert!(kana_variants('カ', 'ガ'));
    assert!(!kana_variants('く', '\u{3008}'));
    assert!(!kana_variants('と', 'も'));
    assert!(!kana_variants('통', '동'));
    assert!(kana_variants('ぱ', 'ば'));
    assert!(kana_variants('ヴ', 'ウ'));
    assert!(kana_variants('ヶ', 'ケ'));
    assert!(kana_variants('ヺ', 'ヲ'));
    assert!(kana_variants('ゞ', 'ゝ'));
    assert!(kana_variants('ヾ', 'ヽ'));
    assert!(!kana_variants('か', 'き'));
    assert!(!kana_variants('ち', 'っ'));
    assert!(!kana_variants('て', 'づ'));
    assert!(!kana_variants('か', 'カ'));
    assert!(!kana_variants('゛', '゜'));
}

#[test]
fn a_han_character_takes_fewer_neighbours_than_a_syllable() {
    assert_eq!(neighbours_of('語'), Some(2));
    assert_eq!(neighbours_of('통'), Some(6));
    assert_eq!(neighbours_of('l'), None);
}
