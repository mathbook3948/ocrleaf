use super::*;

#[test]
fn jacobi_recovers_a_known_spectrum() {
    let matrix = [2.0, 1.0, 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 5.0];
    let eigen = jacobi_eigen(&matrix, 3);
    let expected = [5.0, 3.0, 1.0];
    for (value, want) in eigen.values.iter().zip(expected) {
        assert!((value - want).abs() < 1e-9, "{value} vs {want}");
    }
    for row in 0..3 {
        let v = &eigen.vectors[row * 3..(row + 1) * 3];
        for i in 0..3 {
            let av: f64 = (0..3).map(|j| matrix[i * 3 + j] * v[j]).sum();
            assert!((av - eigen.values[row] * v[i]).abs() < 1e-9);
        }
    }
}

#[test]
fn lda_separates_two_classes_along_their_difference() {
    let mut moments = Moments::new(2, 2);
    for i in 0..50 {
        let noise = (i % 5) as f64 * 0.1 - 0.2;
        moments.add(0, &[0.0 + noise, 3.0 + noise * 0.5]);
        moments.add(1, &[4.0 + noise, 3.0 - noise * 0.5]);
    }
    let projection = fit(&moments, 1, 0.001, 2);
    let a = projection.centroids[0];
    let b = projection.centroids[1];
    assert!((a - b).abs() > 5.0);
    assert!(projection.matrix[0].abs() > projection.matrix[1].abs());
}

#[test]
fn moments_merge_like_a_single_pass() {
    let samples = [[1.0, 2.0], [3.0, 1.0], [0.5, 0.5], [2.0, 2.0]];
    let mut whole = Moments::new(2, 2);
    let mut first = Moments::new(2, 2);
    let mut second = Moments::new(2, 2);
    for (i, sample) in samples.iter().enumerate() {
        whole.add(i % 2, sample);
        if i < 2 {
            first.add(i % 2, sample);
        } else {
            second.add(i % 2, sample);
        }
    }
    first.merge_at(&second, 0);
    assert_eq!(first.count, whole.count);
    assert_eq!(first.sums, whole.sums);
    assert_eq!(first.second, whole.second);
}
