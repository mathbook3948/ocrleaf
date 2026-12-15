use super::*;

#[test]
fn blocks_give_their_kinds() {
    assert_eq!(kind_of('한'), Kind::Hangul);
    assert_eq!(kind_of('ㅏ'), Kind::Hangul);
    assert_eq!(kind_of('語'), Kind::Ideographic);
    assert_eq!(kind_of('ひ'), Kind::Ideographic);
    assert_eq!(kind_of('カ'), Kind::Ideographic);
    assert_eq!(kind_of('。'), Kind::Ideographic);
    assert_eq!(kind_of('，'), Kind::Ideographic);
    assert_eq!(kind_of('５'), Kind::Ideographic);
    assert_eq!(kind_of('a'), Kind::Latin);
    assert_eq!(kind_of('5'), Kind::Latin);
    assert_eq!(kind_of(','), Kind::Latin);
}
