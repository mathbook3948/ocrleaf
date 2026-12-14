use super::*;

#[test]
fn first_outputs_match_the_reference_sequence() {
    let mut rng = SplitMix64::new(0);
    assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(rng.next_u64(), 0x6E78_9E6A_A1B9_65F4);
}

#[test]
fn below_stays_in_range() {
    let mut rng = SplitMix64::new(42);
    for _ in 0..1000 {
        assert!(rng.below(7) < 7);
    }
}

#[test]
fn same_seed_same_stream() {
    let mut a = SplitMix64::new(9);
    let mut b = SplitMix64::new(9);
    assert_eq!(a.next_u64(), b.next_u64());
}
