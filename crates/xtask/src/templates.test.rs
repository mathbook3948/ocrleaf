use super::*;

#[test]
fn quantizing_rounds_and_clamps() {
    assert_eq!(
        quantize(&[0.0, 1.0, -1.0, 1000.0, -1000.0], 100.0),
        vec![0, 100, -100, 127, -127]
    );
}

#[test]
fn the_hash_depends_on_every_part_and_their_boundaries() {
    assert_eq!(fnv1a(&[b"ab", b"c"]), fnv1a(&[b"ab", b"c"]));
    assert_ne!(fnv1a(&[b"ab", b"c"]), fnv1a(&[b"a", b"bc"]));
    assert_ne!(fnv1a(&[b"abc"]), fnv1a(&[b"abd"]));
}

fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    }
}

#[test]
fn no_setting_gives_the_committed_options() {
    let options = Options::from_vars(&vars(&[])).unwrap();
    assert_eq!(options, Options::committed());
    assert!(!options.experiment);
}

#[test]
fn the_thread_count_alone_is_not_an_experiment() {
    let options = Options::from_vars(&vars(&[("OCRLEAF_THREADS", "1")])).unwrap();
    assert_eq!(options.threads, 1);
    assert!(!options.experiment);
}

#[test]
fn every_setting_that_changes_the_templates_marks_an_experiment() {
    let settings: [(&str, &str); 7] = [
        ("OCRLEAF_STRIDE", "9"),
        ("OCRLEAF_ONLY", "lato"),
        ("OCRLEAF_HARVEST_PTS", "11"),
        ("OCRLEAF_HARVEST_REPEATS", "2"),
        ("OCRLEAF_HARVEST_KANA", "0"),
        ("OCRLEAF_RENDER_PX", "16,24"),
        ("OCRLEAF_REPORT_ONLY", "1"),
    ];
    for setting in settings {
        let options = Options::from_vars(&vars(&[setting])).unwrap();
        assert!(options.experiment, "{}", setting.0);
        assert_ne!(options, Options::committed());
    }
}

#[test]
fn lists_and_numbers_are_read_and_bad_ones_are_refused() {
    let options = Options::from_vars(&vars(&[
        ("OCRLEAF_HARVEST_PTS", "none"),
        ("OCRLEAF_RENDER_PX", "16,20.5"),
    ]))
    .unwrap();
    assert!(options.design.point_sizes.is_empty());
    assert_eq!(options.render_sizes, vec![16.0, 20.5]);
    assert!(Options::from_vars(&vars(&[("OCRLEAF_STRIDE", "x")])).is_err());
    assert!(Options::from_vars(&vars(&[("OCRLEAF_HARVEST_PTS", "7,,9")])).is_err());
}

#[test]
fn units_come_back_in_unit_order_whatever_the_thread_count() {
    let work = |unit: usize| {
        (0..1000)
            .map(|k| 1.0 / (1.0 + (unit * k) as f64))
            .sum::<f64>()
    };
    let one = run_units(37, 1, &work);
    let four = run_units(37, 4, &work);
    let nine = run_units(37, 9, &work);
    assert_eq!(one.len(), 37);
    assert_eq!(one, four);
    assert_eq!(one, nine);
    assert_eq!(one[5], work(5));
}

#[test]
fn a_file_is_the_same_file_by_any_path_to_it() {
    let here = std::env::current_dir().unwrap();
    assert!(same_file(&here, &here.join(".")));
    assert!(!same_file(&here, &here.join("..")));
    assert!(!same_file(Path::new("a"), Path::new("b")));
}

fn cached_fonts_exist(root: &Path) -> bool {
    root.join(".cache/fonts/gowun-dodum.ttf").exists()
        && root.join(".cache/fonts/lato.ttf").exists()
        && root.join(".cache/fonts/dm-sans.ttf").exists()
        && root.join(".cache/fonts/ibm-plex-sans-kr.ttf").exists()
}

#[test]
#[ignore = "builds a reduced template file twice from the cached fonts, run by hand in release mode"]
fn one_thread_and_four_threads_build_the_same_bytes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        cached_fonts_exist(&root),
        "run mise run templates once to fill the font cache"
    );
    let reduced = |threads: usize| Options {
        threads,
        stride: 40,
        only: ["ibm-plex-sans-kr", "lato", "gowun-dodum", "dm-sans"]
            .map(String::from)
            .to_vec(),
        ..Options::committed()
    };
    let bytes = |threads: usize| serialize(&build(&root, &reduced(threads)).unwrap().unwrap());
    let single = bytes(1);
    assert!(Templates::parse(&single).unwrap().classes > 100);
    assert_eq!(single, bytes(4));
}

#[test]
fn a_middle_shape_is_kept_for_a_full_width_mark_that_the_centered_fonts_draw_elsewhere() {
    let mark = ClassShape {
        height: 280,
        offset: 104,
        width: 283,
    };
    let han = ClassShape {
        height: 900,
        offset: 380,
        width: 900,
    };
    let raised = ClassShape {
        offset: 359,
        ..mark
    };
    let chars = ['a', '\u{3001}', '\u{3002}', '\u{4E00}'];
    let kept = ['\u{3001}', '\u{3002}', '\u{4E00}'];
    let shapes = [mark, mark, han];
    let centered = [Some(raised), Some(raised), Some(mark), Some(raised)];
    assert_eq!(middles(&kept, &shapes, &chars, &centered), [(0, raised)]);
    assert!(middles(&kept, &shapes, &chars, &[None; 4]).is_empty());
}

#[test]
#[ignore = "draws every template font from the cache, run by hand in release mode"]
fn the_committed_middle_shapes_are_those_of_the_fonts_of_traditional_chinese() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        cached_fonts_exist(&root),
        "run mise run templates once to fill the font cache"
    );
    let all = instances(&root, &[]).unwrap();
    let centered: Vec<&str> = all
        .iter()
        .filter(|instance| sets_marks_in_the_middle(&instance.font, &SIZES))
        .map(|instance| instance.name.as_str())
        .collect();
    assert_eq!(
        centered,
        [
            "noto-serif-tc-400",
            "noto-serif-tc-700",
            "lxgw-wenkai-tc",
            "huninn",
            "iansui"
        ]
    );
    let bytes = fs::read(root.join(OUTPUT)).unwrap();
    let held = Templates::parse(&bytes).unwrap();
    let chars: Vec<char> = held.chars().chars().collect();
    let shapes: Vec<ClassShape> = (0..held.classes).map(|class| held.shape(class)).collect();
    let refs: Vec<&Instance> = all.iter().collect();
    let built = middles(
        &chars,
        &shapes,
        &chars,
        &middle_shapes(&chars, &refs, &SIZES),
    );
    assert!(!built.is_empty());
    for class in 0..held.classes {
        let wanted = built
            .iter()
            .find(|&&(at, _)| at as usize == class)
            .map(|&(_, shape)| shape);
        assert_eq!(held.middle(class), wanted);
    }
}
