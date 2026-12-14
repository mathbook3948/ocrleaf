use super::*;

#[test]
fn every_grid_is_sorted_and_inside_the_range_the_file_accepts() {
    for grid in [
        &REJECTS[..],
        &EDGES,
        &INNER_GAPS,
        &WIDES,
        &JUNKS,
        &LAMBDAS,
        &SPACE_GAINS,
    ] {
        assert!(grid.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(grid.iter().all(|&value| value <= 1 << 20));
    }
}
