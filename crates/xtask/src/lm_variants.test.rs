use super::*;

const TABLE: &str = "# header\n说\t說\n发\t發 髮\n后\t后 後\n里\t裡 里\n";

#[test]
fn the_first_variant_that_differs_is_the_traditional_form() {
    let map = parse(TABLE);
    assert_eq!(map.get(&'说'), Some(&'說'));
    assert_eq!(map.get(&'发'), Some(&'發'));
    assert_eq!(map.get(&'里'), Some(&'裡'));
    assert_eq!(map.get(&'后'), None);
}

#[test]
fn a_line_changes_only_where_a_character_has_a_variant() {
    let map = parse(TABLE);
    assert_eq!(traditionalize("说发后", &map), Some("說發后".to_string()));
    assert_eq!(traditionalize("后abc", &map), None);
}
