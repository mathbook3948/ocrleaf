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
