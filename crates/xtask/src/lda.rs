pub struct Eigen {
    pub values: Vec<f64>,
    pub vectors: Vec<f64>,
}

pub fn jacobi_eigen(matrix: &[f64], n: usize) -> Eigen {
    let mut a = matrix.to_vec();
    let mut v = vec![0f64; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    for _sweep in 0..30 {
        let mut off = 0.0;
        let mut diag = 0.0;
        for i in 0..n {
            diag += a[i * n + i] * a[i * n + i];
            for j in i + 1..n {
                off += a[i * n + j] * a[i * n + j];
            }
        }
        if off <= 1e-22 * diag.max(1e-300) {
            break;
        }
        for p in 0..n - 1 {
            for q in p + 1..n {
                let apq = a[p * n + q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q * n + q] - a[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k * n + p], a[k * n + q]);
                    a[k * n + p] = c * akp - s * akq;
                    a[k * n + q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p * n + k], a[q * n + k]);
                    a[p * n + k] = c * apk - s * aqk;
                    a[q * n + k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k * n + p], v[k * n + q]);
                    v[k * n + p] = c * vkp - s * vkq;
                    v[k * n + q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&x, &y| a[y * n + y].total_cmp(&a[x * n + x]).then(x.cmp(&y)));
    let values = order.iter().map(|&i| a[i * n + i]).collect();
    let mut vectors = vec![0f64; n * n];
    for (row, &i) in order.iter().enumerate() {
        for k in 0..n {
            vectors[row * n + k] = v[k * n + i];
        }
    }
    Eigen { values, vectors }
}

pub struct Moments {
    pub n: usize,
    pub count: Vec<f64>,
    pub sums: Vec<f64>,
    pub second: Vec<f64>,
}

impl Moments {
    pub fn new(n: usize, classes: usize) -> Self {
        Self {
            n,
            count: vec![0.0; classes],
            sums: vec![0.0; classes * n],
            second: vec![0.0; n * n],
        }
    }

    pub fn add(&mut self, class: usize, x: &[f64]) {
        let n = self.n;
        self.count[class] += 1.0;
        for (sum, &value) in self.sums[class * n..(class + 1) * n].iter_mut().zip(x) {
            *sum += value;
        }
        for i in 0..n {
            let xi = x[i];
            let row = &mut self.second[i * n + i..(i + 1) * n];
            for (slot, &xj) in row.iter_mut().zip(&x[i..]) {
                *slot += xi * xj;
            }
        }
    }

    pub fn merge_at(&mut self, other: &Moments, first_class: usize) {
        let n = self.n;
        for (a, b) in self.count[first_class..].iter_mut().zip(&other.count) {
            *a += b;
        }
        for (a, b) in self.sums[first_class * n..].iter_mut().zip(&other.sums) {
            *a += b;
        }
        for (a, b) in self.second.iter_mut().zip(&other.second) {
            *a += b;
        }
    }
}

pub struct Projection {
    pub matrix: Vec<f64>,
    pub centroids: Vec<f64>,
}

fn parallel_rows<F>(rows: usize, threads: usize, out: &mut [f64], width: usize, work: F)
where
    F: Fn(usize, &mut [f64]) + Sync,
{
    let per = rows.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (chunk, slice) in out.chunks_mut(per * width).enumerate() {
            let work = &work;
            scope.spawn(move || {
                for (offset, row) in slice.chunks_mut(width).enumerate() {
                    work(chunk * per + offset, row);
                }
            });
        }
    });
}

pub fn fit(moments: &Moments, keep: usize, ridge: f64, threads: usize) -> Projection {
    let n = moments.n;
    let classes = moments.count.len();
    let total: f64 = moments.count.iter().sum();
    let mut mean = vec![0f64; n];
    for class in 0..classes {
        for k in 0..n {
            mean[k] += moments.sums[class * n + k];
        }
    }
    for value in &mut mean {
        *value /= total;
    }
    let mut class_means = vec![0f64; classes * n];
    for class in 0..classes {
        let count = moments.count[class].max(1.0);
        for k in 0..n {
            class_means[class * n + k] = moments.sums[class * n + k] / count;
        }
    }
    let mut within = moments.second.clone();
    for i in 0..n {
        for j in i..n {
            let mut shared = 0.0;
            for class in 0..classes {
                shared +=
                    moments.count[class] * class_means[class * n + i] * class_means[class * n + j];
            }
            within[i * n + j] = (within[i * n + j] - shared) / total;
        }
    }
    for i in 0..n {
        for j in 0..i {
            within[i * n + j] = within[j * n + i];
        }
    }
    let trace: f64 = (0..n).map(|i| within[i * n + i]).sum();
    for i in 0..n {
        within[i * n + i] += ridge * trace / n as f64;
    }
    let eigen = jacobi_eigen(&within, n);
    let mut whitener = vec![0f64; n * n];
    for i in 0..n {
        let scale = 1.0 / eigen.values[i].max(1e-30).sqrt();
        for k in 0..n {
            whitener[i * n + k] = eigen.vectors[i * n + k] * scale;
        }
    }
    let mut whitened = vec![0f64; classes * n];
    parallel_rows(classes, threads, &mut whitened, n, |class, row| {
        let centered: Vec<f64> = (0..n)
            .map(|k| class_means[class * n + k] - mean[k])
            .collect();
        for (i, slot) in row.iter_mut().enumerate() {
            let w = &whitener[i * n..(i + 1) * n];
            *slot = w.iter().zip(&centered).map(|(a, b)| a * b).sum();
        }
    });
    let mut between = vec![0f64; n * n];
    parallel_rows(n, threads, &mut between, n, |i, row| {
        for class in 0..classes {
            let zi = whitened[class * n + i] * moments.count[class];
            let z = &whitened[class * n..(class + 1) * n];
            for (slot, &zj) in row.iter_mut().zip(z) {
                *slot += zi * zj;
            }
        }
        for slot in row.iter_mut() {
            *slot /= total;
        }
    });
    let discriminant = jacobi_eigen(&between, n);
    let keep = keep.min(n);
    let mut matrix = vec![0f64; keep * n];
    parallel_rows(keep, threads, &mut matrix, n, |d, row| {
        let v = &discriminant.vectors[d * n..(d + 1) * n];
        for i in 0..n {
            let mut sum = 0.0;
            for j in 0..n {
                sum += v[j] * whitener[j * n + i];
            }
            row[i] = sum;
        }
    });
    let mut centroids = vec![0f64; classes * keep];
    parallel_rows(classes, threads, &mut centroids, keep, |class, row| {
        let mu = &class_means[class * n..(class + 1) * n];
        for (d, slot) in row.iter_mut().enumerate() {
            *slot = matrix[d * n..(d + 1) * n]
                .iter()
                .zip(mu)
                .map(|(a, b)| a * b)
                .sum();
        }
    });
    Projection { matrix, centroids }
}

#[cfg(test)]
#[path = "lda.test.rs"]
mod tests;
