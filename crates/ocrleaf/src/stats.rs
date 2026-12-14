/// The median of the values, or zero when there are none, from a histogram, so the work is
/// linear in the values plus the largest value.
pub(crate) fn median(values: impl Iterator<Item = u32> + Clone) -> u32 {
    let count = values.clone().count();
    if count == 0 {
        return 0;
    }
    let largest = values.clone().max().unwrap_or(0) as usize;
    let mut histogram = vec![0u32; largest + 1];
    for value in values {
        histogram[value as usize] += 1;
    }
    let mut seen = 0usize;
    for (value, &number) in histogram.iter().enumerate() {
        seen += number as usize;
        if seen * 2 > count {
            return value as u32;
        }
    }
    largest as u32
}

/// The value at which half of the total weight lies at or below it, or zero when there is no weight.
pub(crate) fn weighted_median(values: impl Iterator<Item = (u32, u32)> + Clone) -> u32 {
    let largest = values.clone().map(|(value, _)| value).max().unwrap_or(0) as usize;
    let mut histogram = vec![0u64; largest + 1];
    let mut total = 0u64;
    for (value, weight) in values {
        histogram[value as usize] += u64::from(weight);
        total += u64::from(weight);
    }
    let mut seen = 0u64;
    for (value, &weight) in histogram.iter().enumerate() {
        seen += weight;
        if seen * 2 > total {
            return value as u32;
        }
    }
    0
}

#[cfg(test)]
#[path = "stats.test.rs"]
mod tests;
