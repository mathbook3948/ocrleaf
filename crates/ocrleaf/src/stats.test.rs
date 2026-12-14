use super::*;

#[test]
fn median_of_values() {
    assert_eq!(median([5u32, 1, 9].into_iter()), 5);
    assert_eq!(median([2u32, 2, 3, 3].into_iter()), 3);
    assert_eq!(median(std::iter::empty()), 0);
    assert_eq!(median([7u32].into_iter()), 7);
}

#[test]
fn weighted_median_follows_the_weight() {
    assert_eq!(
        weighted_median([(10u32, 1u32), (50, 1), (60, 10)].into_iter()),
        60
    );
    assert_eq!(weighted_median([(10u32, 5u32), (50, 1)].into_iter()), 10);
    assert_eq!(weighted_median(std::iter::empty()), 0);
}
