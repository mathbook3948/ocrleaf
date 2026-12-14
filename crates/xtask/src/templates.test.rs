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

#[test]
fn an_unset_variable_gives_the_default() {
    assert_eq!(env_number("OCRLEAF_NO_SUCH_SETTING", 3.5), 3.5);
}
