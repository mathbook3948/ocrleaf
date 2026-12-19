use super::*;

fn sample() -> TemplateData {
    let chars = vec!['!', 'a', '\u{AC00}', '\u{4E00}'];
    let mut sorted = chars.clone();
    sorted.sort();
    TemplateData {
        chars: sorted,
        dim_full: 6,
        dim_coarse: 2,
        multiplier: 1234,
        shift: 20,
        unit_x256: 700,
        params: Params::default(),
        projection: (0..6 * FEATURE_DIM).map(|i| (i % 200) as i8).collect(),
        centroids: (0..4 * 6).map(|i| (i as i8) - 10).collect(),
        shapes: (0..4)
            .map(|i| ClassShape {
                height: 100 * i,
                offset: -5 * i,
                width: 7 + i,
            })
            .collect(),
    }
}

#[test]
fn a_written_file_parses_back() {
    let data = sample();
    let bytes = serialize(&data);
    let parsed = Templates::parse(&bytes).unwrap();
    assert_eq!(parsed.classes, 4);
    assert_eq!(parsed.multiplier, 1234);
    assert_eq!(parsed.unit_x256, 700);
    for (class, &c) in data.chars.iter().enumerate() {
        assert_eq!(parsed.char_of(class), c);
        assert_eq!(parsed.class_of(c), Some(class));
        assert_eq!(parsed.shape(class), data.shapes[class]);
        let row = &data.centroids[class * 6..(class + 1) * 6];
        let coarse: Vec<i8> = parsed.coarse(class).iter().map(|&b| b as i8).collect();
        let fine: Vec<i8> = parsed.fine(class).iter().map(|&b| b as i8).collect();
        assert_eq!(coarse, row[..2]);
        assert_eq!(fine, row[2..]);
    }
    assert_eq!(parsed.class_of('z'), None);
    let first_row: Vec<i8> = parsed.projection_row(0).iter().map(|&b| b as i8).collect();
    assert_eq!(first_row, data.projection[..FEATURE_DIM]);
}

#[test]
fn writing_twice_gives_the_same_bytes() {
    assert_eq!(serialize(&sample()), serialize(&sample()));
}

#[test]
fn character_lookup_crosses_index_blocks() {
    let chars: Vec<char> = (0..600u32)
        .map(|i| char::from_u32(0x4E00 + i).unwrap())
        .collect();
    let data = TemplateData {
        shapes: vec![ClassShape::default(); 600],
        centroids: vec![0; 600 * 6],
        chars: chars.clone(),
        ..sample()
    };
    let bytes = serialize(&data);
    let parsed = Templates::parse(&bytes).unwrap();
    for class in [0, 255, 256, 511, 512, 599] {
        assert_eq!(parsed.char_of(class), chars[class]);
    }
}

#[test]
fn damaged_files_are_refused() {
    let bytes = serialize(&sample());
    assert_eq!(
        Templates::parse(&bytes[..10]).unwrap_err(),
        TemplateError::Header
    );
    let mut wrong = bytes.clone();
    wrong[0] = b'X';
    assert_eq!(Templates::parse(&wrong).unwrap_err(), TemplateError::Header);
    assert_eq!(
        Templates::parse(&bytes[..bytes.len() - 1]).unwrap_err(),
        TemplateError::Layout
    );
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(
        Templates::parse(&longer).unwrap_err(),
        TemplateError::Layout
    );
    let mut dims = bytes.clone();
    dims[8] = 7;
    assert_eq!(
        Templates::parse(&dims).unwrap_err(),
        TemplateError::Dimensions
    );
}

#[test]
fn the_weights_survive_a_round_trip_and_zero_divisors_are_refused() {
    let params = Params {
        height_weight: 41,
        offset_weight: 7,
        width_weight: 0,
        tolerance_milli: 95,
        rare_penalty: 300,
        em_start_percent: 90,
        em_step_percent: 5,
        candidates: 3,
    };
    let data = TemplateData { params, ..sample() };
    assert_eq!(Templates::parse(&serialize(&data)).unwrap().params, params);
    for slot in [11, 14, 15] {
        let mut bytes = serialize(&sample());
        bytes[8 + 4 * slot..12 + 4 * slot].fill(0);
        assert_eq!(Templates::parse(&bytes).unwrap_err(), TemplateError::Range);
    }
}

const REAL: &[u8] = include_bytes!("../data/templates.bin");

fn with_field(bytes: &[u8], slot: usize, value: u32) -> Vec<u8> {
    let mut patched = bytes.to_vec();
    patched[8 + 4 * slot..12 + 4 * slot].copy_from_slice(&value.to_le_bytes());
    patched
}

fn real_field(slot: usize) -> u32 {
    read_u32(REAL, 8 + 4 * slot)
}

#[test]
fn the_real_file_parses() {
    let parsed = Templates::parse(REAL).unwrap();
    assert_eq!(parsed.classes as u32, real_field(3));
    assert!(parsed.dim_full <= MAX_DIM_FULL);
}

#[test]
fn every_header_field_out_of_range_is_refused() {
    let classes = real_field(3);
    let chars_len = real_field(4);
    let cases: [(usize, &[u32], TemplateError); 16] = [
        (0, &[0, 7, 513, u32::MAX], TemplateError::Dimensions),
        (1, &[0, 31, 161, 4096, u32::MAX], TemplateError::Dimensions),
        (2, &[0, 161, u32::MAX], TemplateError::Dimensions),
        (3, &[0, 0x11_0001, u32::MAX], TemplateError::Dimensions),
        (
            4,
            &[0, chars_len - 1, chars_len + 1, u32::MAX],
            TemplateError::Layout,
        ),
        (5, &[0, 0x8000_0000, u32::MAX], TemplateError::Range),
        (6, &[0, 63, 64, 200, u32::MAX], TemplateError::Range),
        (7, &[0, MAX_UNIT_X256 + 1, u32::MAX], TemplateError::Range),
        (8, &[MAX_WEIGHT + 1, u32::MAX], TemplateError::Range),
        (9, &[MAX_WEIGHT + 1, u32::MAX], TemplateError::Range),
        (10, &[MAX_WEIGHT + 1, u32::MAX], TemplateError::Range),
        (
            11,
            &[0, MAX_TOLERANCE_MILLI + 1, u32::MAX],
            TemplateError::Range,
        ),
        (12, &[MAX_RARE_PENALTY + 1, u32::MAX], TemplateError::Range),
        (
            13,
            &[0, MAX_EM_START_PERCENT + 1, u32::MAX],
            TemplateError::Range,
        ),
        (
            14,
            &[0, MAX_EM_STEP_PERCENT + 1, u32::MAX],
            TemplateError::Range,
        ),
        (
            15,
            &[0, SHORTLIST as u32 + 1, u32::MAX],
            TemplateError::Range,
        ),
    ];
    for (slot, values, expected) in cases {
        for &value in values {
            let patched = with_field(REAL, slot, value);
            assert_eq!(
                Templates::parse(&patched).unwrap_err(),
                expected,
                "field {slot} set to {value}"
            );
        }
    }
    for wrong in [classes - 1, classes + 1] {
        let patched = with_field(REAL, 3, wrong);
        assert_eq!(
            Templates::parse(&patched).unwrap_err(),
            TemplateError::Layout
        );
    }
}

#[test]
fn a_damaged_character_list_or_index_is_refused() {
    let chars_at = HEADER_LEN;
    let index_at = chars_at + real_field(4) as usize;
    let index_count = (real_field(3) as usize).div_ceil(INDEX_SPAN) + 1;
    let patches: [(usize, &[u8]); 3] = [
        (chars_at + 1, &[0xFF]),
        (chars_at, &[REAL[chars_at + 1]]),
        (chars_at + 1, &[REAL[chars_at]]),
    ];
    for (at, bytes) in patches {
        let mut patched = REAL.to_vec();
        patched[at..at + bytes.len()].copy_from_slice(bytes);
        assert_eq!(
            Templates::parse(&patched).unwrap_err(),
            TemplateError::Layout,
            "byte {at}"
        );
    }
    for entry in 0..index_count {
        let at = index_at + 4 * entry;
        let stored = read_u32(REAL, at);
        for wrong in [stored + 1, stored.wrapping_sub(1), 0, u32::MAX] {
            if wrong == stored {
                continue;
            }
            let mut patched = REAL.to_vec();
            patched[at..at + 4].copy_from_slice(&wrong.to_le_bytes());
            assert_eq!(
                Templates::parse(&patched).unwrap_err(),
                TemplateError::Layout,
                "entry {entry} set to {wrong}"
            );
        }
    }
}

#[test]
fn a_cut_or_extended_real_file_is_refused() {
    for length in [
        0,
        7,
        8,
        HEADER_LEN - 1,
        HEADER_LEN,
        HEADER_LEN + 1,
        REAL.len() - 1,
    ] {
        assert!(
            Templates::parse(&REAL[..length]).is_err(),
            "length {length}"
        );
    }
    let mut longer = REAL.to_vec();
    longer.push(0);
    assert!(Templates::parse(&longer).is_err());
}

#[test]
fn unsorted_or_repeated_characters_are_refused() {
    let mut data = sample();
    data.chars = vec!['b', 'a', 'c', 'd'];
    assert_eq!(
        Templates::parse(&serialize(&data)).unwrap_err(),
        TemplateError::Layout
    );
    data.chars = vec!['a', 'a', 'c', 'd'];
    assert_eq!(
        Templates::parse(&serialize(&data)).unwrap_err(),
        TemplateError::Layout
    );
}

#[test]
fn replacing_the_weights_keeps_everything_else_and_refuses_a_zero_divisor() {
    let params = Params {
        height_weight: 20,
        candidates: 8,
        ..Params::default()
    };
    let replaced = with_params(&serialize(&sample()), &params).unwrap();
    assert_eq!(replaced, serialize(&TemplateData { params, ..sample() }));
    let zero = Params {
        tolerance_milli: 0,
        ..params
    };
    assert_eq!(
        with_params(&serialize(&sample()), &zero).unwrap_err(),
        TemplateError::Range
    );
}
