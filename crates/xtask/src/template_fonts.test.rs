use super::*;

const HASH: &str = "7ed9e8653a8ed04285d51dc343ffea6eb3d9c73afc27383ea8929ee4ffd03205";

fn committed() -> Vec<TemplateFont> {
    parse_template_fonts(include_str!("../templates/fonts.tsv")).unwrap()
}

fn eval_fonts() -> Vec<FontEntry> {
    parse_fonts(include_str!("../../../eval/fonts.tsv")).unwrap()
}

#[test]
fn rows_are_parsed_with_their_weights() {
    let tsv = format!(
        "{HEADER}\na\tofl/x/Y.ttf\t{HASH}\t400,700\ttrain\tsans\nb\tofl/z/Z.ttf\t{HASH}\t-\tholdout\tserif\n"
    );
    let fonts = parse_template_fonts(&tsv).unwrap();
    assert_eq!(fonts[0].weights, vec![400, 700]);
    assert!(fonts[1].weights.is_empty());
    assert!(!fonts[0].holdout);
    assert!(fonts[1].holdout);
    assert!(!fonts[0].serif);
    assert!(fonts[1].serif);
}

#[test]
fn bad_rows_are_refused() {
    assert!(parse_template_fonts("name\tpath\tsha256\n").is_err());
    assert!(parse_template_fonts(&format!("{HEADER}\na\tofl/x/Y.ttf\t{HASH}\n")).is_err());
    for tail in [
        "bold\ttrain\tsans",
        "-\tvalidation\tsans",
        "-\ttrain\tround",
        "-\ttrain",
    ] {
        assert!(
            parse_template_fonts(&format!("{HEADER}\na\tofl/x/Y.ttf\t{HASH}\t{tail}\n")).is_err()
        );
    }
    assert!(
        parse_template_fonts(&format!(
            "{HEADER}\na\tapache/x/Y.ttf\t{HASH}\t-\ttrain\tsans\n"
        ))
        .is_err()
    );
}

#[test]
fn template_fonts_never_include_an_evaluation_font() {
    assert_eq!(overlaps(&committed(), &eval_fonts()), Vec::<String>::new());
}

#[test]
fn the_overlap_check_catches_a_shared_family() {
    let eval = eval_fonts();
    let sibling = format!(
        "{HEADER}\nx\t{}\t{HASH}\t-\ttrain\tsans\n",
        eval[0].path.replace("Regular", "Bold")
    );
    assert_eq!(
        overlaps(&parse_template_fonts(&sibling).unwrap(), &eval).len(),
        1
    );
}

#[test]
fn the_overlap_check_catches_a_shared_design_under_another_family_name() {
    let eval = eval_fonts();
    let sibling = eval
        .iter()
        .find(|font| design(&font.path) == "source-han-sans")
        .unwrap();
    for directory in ["notosanskr", "notosansjp", "sourcesans3"] {
        let template = format!("{HEADER}\nx\tofl/{directory}/X.ttf\t{HASH}\t-\ttrain\tsans\n");
        assert_eq!(
            overlaps(
                &parse_template_fonts(&template).unwrap(),
                std::slice::from_ref(sibling)
            )
            .len(),
            1,
            "{directory}"
        );
    }
}

#[test]
fn source_han_designs_are_one_family_each() {
    let sans = ["notosanskr", "notosansjp", "notosanssc", "notosanstc"];
    let serif = ["notoserifkr", "notoserifjp", "notoserifsc", "notoseriftc"];
    for group in [sans, serif] {
        let paths: Vec<String> = group
            .iter()
            .map(|directory| format!("ofl/{directory}/X.ttf"))
            .collect();
        assert!(paths.iter().all(|path| design(path) == design(&paths[0])));
    }
    assert_ne!(
        design("ofl/notosanssc/X.ttf"),
        design("ofl/notoserifsc/X.ttf")
    );
    assert_eq!(design("ofl/lato/X.ttf"), "lato");
}

#[test]
fn the_holdout_has_one_font_of_each_cjk_script_and_two_latin() {
    let held: Vec<String> = committed()
        .into_iter()
        .filter(|font| font.holdout)
        .map(|font| font.entry.name)
        .collect();
    assert_eq!(
        held,
        [
            "gowun-dodum",
            "zen-kaku-gothic-new",
            "lora",
            "dm-sans",
            "zcool-xiaowei"
        ]
    );
}

#[test]
fn names_paths_and_families_of_templates_are_unique() {
    let fonts = committed();
    let mut names: Vec<&str> = fonts.iter().map(|f| f.entry.name.as_str()).collect();
    let mut paths: Vec<&str> = fonts.iter().map(|f| f.entry.path.as_str()).collect();
    let mut families: Vec<&str> = fonts.iter().map(|f| family(&f.entry.path)).collect();
    for list in [&mut names, &mut paths, &mut families] {
        list.sort();
        let before = list.len();
        list.dedup();
        assert_eq!(before, list.len());
    }
}

#[test]
fn names_do_not_collide_with_evaluation_font_names() {
    let eval = eval_fonts();
    assert!(
        committed()
            .iter()
            .all(|t| eval.iter().all(|e| e.name != t.entry.name))
    );
}
