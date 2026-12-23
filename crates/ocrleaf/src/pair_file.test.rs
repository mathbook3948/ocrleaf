use super::*;
use crate::template_file::ClassShape;
use crate::template_file::Params;
use crate::template_file::TemplateData;
use crate::template_file::serialize as serialize_templates;

const DIM: usize = 3;

fn template_bytes(chars: &str, seed: usize) -> Vec<u8> {
    let classes = chars.chars().count();
    serialize_templates(&TemplateData {
        chars: chars.chars().collect(),
        dim_full: DIM,
        dim_coarse: 1,
        multiplier: 1,
        shift: 1,
        unit_x256: 256,
        params: Params::default(),
        projection: (0..DIM * FEATURE_DIM)
            .map(|i| ((i + seed) % 7) as i8)
            .collect(),
        centroids: vec![0; classes * DIM],
        shapes: vec![ClassShape::default(); classes],
        variants: Vec::new(),
        reaches: Vec::new(),
        bearings: Vec::new(),
        systems: Vec::new(),
        middles: Vec::new(),
    })
}

fn pair(first: u32, second: u32, threshold: i32, weights: [i8; DIM]) -> Pair {
    Pair {
        first,
        second,
        threshold,
        scale: 3 << 16,
        weights: weights.to_vec(),
    }
}

fn verdict(winner: u32, loser: u32, gap: u32) -> Option<Verdict> {
    Some(Verdict { winner, loser, gap })
}

fn sample(templates: &Templates) -> Vec<u8> {
    serialize(
        &[pair(0, 2, 10, [1, 0, 0]), pair(1, 3, -5, [0, -2, 1])],
        templates,
    )
}

#[test]
fn a_stored_pair_chooses_by_the_side_of_its_threshold_and_sets_the_gap_by_the_margin() {
    let template_file = template_bytes("abcd", 0);
    let templates = Templates::parse(&template_file).unwrap();
    let bytes = sample(&templates);
    let pairs = Pairs::parse(&bytes, &templates).unwrap();
    assert_eq!(pairs.judge(0, 2, &[14, 0, 0]), verdict(0, 2, 12));
    assert_eq!(pairs.judge(2, 0, &[14, 0, 0]), verdict(0, 2, 12));
    assert_eq!(pairs.judge(0, 2, &[10, 0, 0]), verdict(2, 0, 0));
    assert_eq!(pairs.judge(2, 0, &[3, 0, 0]), verdict(2, 0, 21));
    assert_eq!(pairs.judge(3, 1, &[0, 0, -9]), verdict(3, 1, 12));
    assert_eq!(pairs.judge(1, 3, &[0, -4, 0]), verdict(1, 3, 39));
}

#[test]
fn every_weight_of_four_bits_is_read_back_with_its_sign() {
    let template_file = template_bytes("abcd", 0);
    let templates = Templates::parse(&template_file).unwrap();
    for weights in [[7, -7, 1], [-1, 0, -7], [-4, 5, 7]] {
        let bytes = serialize(&[pair(0, 2, 0, weights)], &templates);
        assert_eq!(bytes.len(), HEADER_LEN + ENTRY_HEAD + 2);
        let pairs = Pairs::parse(&bytes, &templates).unwrap();
        for (at, weight) in weights.into_iter().enumerate() {
            let mut projected = [0i16; DIM];
            projected[at] = 1;
            let wanted = if weight > 0 {
                verdict(0, 2, 3 * u32::from(weight.unsigned_abs()))
            } else {
                verdict(2, 0, 3 * u32::from(weight.unsigned_abs()))
            };
            assert_eq!(pairs.judge(0, 2, &projected), wanted, "{weights:?} {at}");
        }
    }
}

#[test]
fn a_weight_past_the_peak_is_held_to_it() {
    let template_file = template_bytes("abcd", 0);
    let templates = Templates::parse(&template_file).unwrap();
    let bytes = serialize(&[pair(0, 2, 0, [100, -100, 0])], &templates);
    let pairs = Pairs::parse(&bytes, &templates).unwrap();
    assert_eq!(pairs.judge(0, 2, &[1, 0, 0]), verdict(0, 2, 21));
    assert_eq!(pairs.judge(0, 2, &[0, 1, 0]), verdict(2, 0, 21));
}

#[test]
fn classes_that_form_no_stored_pair_are_left_alone() {
    let template_file = template_bytes("abcd", 0);
    let templates = Templates::parse(&template_file).unwrap();
    let bytes = sample(&templates);
    let pairs = Pairs::parse(&bytes, &templates).unwrap();
    assert_eq!(pairs.judge(0, 1, &[0, 0, 0]), None);
    assert_eq!(pairs.judge(2, 3, &[0, 0, 0]), None);
    assert_eq!(Pairs::EMPTY.judge(0, 2, &[0, 0, 0]), None);
}

#[test]
fn a_file_for_other_templates_is_refused() {
    let template_file = template_bytes("abcd", 0);
    let templates = Templates::parse(&template_file).unwrap();
    let bytes = sample(&templates);
    for (chars, seed) in [("abce", 0), ("abcd", 1)] {
        let other_file = template_bytes(chars, seed);
        let other = Templates::parse(&other_file).unwrap();
        assert_eq!(
            Pairs::parse(&bytes, &other).unwrap_err(),
            TemplateError::Layout
        );
    }
    let mut wider = bytes.clone();
    wider[12] += 1;
    assert_eq!(
        Pairs::parse(&wider, &templates).unwrap_err(),
        TemplateError::Dimensions
    );
    assert_eq!(
        Pairs::parse(&bytes[..bytes.len() - 1], &templates).unwrap_err(),
        TemplateError::Layout
    );
    assert_eq!(
        Pairs::parse(&bytes[..4], &templates).unwrap_err(),
        TemplateError::Header
    );
}

#[test]
fn pairs_out_of_order_or_past_the_classes_are_refused() {
    let template_file = template_bytes("abcd", 0);
    let templates = Templates::parse(&template_file).unwrap();
    let unsorted = serialize(
        &[pair(1, 3, 0, [0; DIM]), pair(0, 2, 0, [0; DIM])],
        &templates,
    );
    let reversed = serialize(&[pair(2, 0, 0, [0; DIM])], &templates);
    let outside = serialize(&[pair(0, 4, 0, [0; DIM])], &templates);
    for bytes in [unsorted, reversed, outside] {
        assert_eq!(
            Pairs::parse(&bytes, &templates).unwrap_err(),
            TemplateError::Range
        );
    }
}
