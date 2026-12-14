use crate::bitmap::BitPage;
use crate::work;

const RADIUS_AT_TARGET: u32 = 25;
const SENSITIVITY_Q16: u64 = 7_168;
const DYNAMIC_RANGE_Q8: u64 = 128 * 256;
const CAP_Q8: u64 = 256;

fn isqrt(value: u64) -> u64 {
    if value < 2 {
        return value;
    }
    let mut root = 0u64;
    let mut bit = 1u64 << ((63 - value.leading_zeros()) & !1);
    let mut rest = value;
    while bit != 0 {
        if rest >= root + bit {
            rest -= root + bit;
            root = (root >> 1) + bit;
        } else {
            root >>= 1;
        }
        bit >>= 2;
    }
    root
}

fn is_ink(pixel: u8, sum: u64, squares: u64, count: u64, k: u64) -> bool {
    let spread = count * squares - sum * sum;
    let deviation_q8 = isqrt((spread << 16) / (count * count));
    let mean_q8 = (sum << 8) / count;
    let factor_q16 = 65_536 - k + k * deviation_q8 / DYNAMIC_RANGE_Q8;
    let sauvola_q8 = (mean_q8 * factor_q16) >> 16;
    let threshold_q8 = sauvola_q8.min(mean_q8.saturating_sub((CAP_Q8 * deviation_q8) >> 8));
    u64::from(pixel) << 8 < threshold_q8
}

/// Turns rows of gray into a packed 1-bit page with Sauvola's adaptive threshold
/// `T = m * (1 + k * (s / R - 1))`, in integer arithmetic, using column sums and sums of squares
/// over a band of rows as in the integral image form of Shafait, Keysers, and Breuel. The
/// threshold is also capped at the local mean minus one deviation, which keeps the edge of a
/// stroke near the middle of its gray ramp. It holds the band, never the gray page.
#[derive(Debug)]
pub(crate) struct Binarizer {
    width: usize,
    height: usize,
    radius: usize,
    k: u64,
    ring_rows: usize,
    ring: Vec<u8>,
    sums: Vec<u32>,
    squares: Vec<u64>,
    received: usize,
    emitted: usize,
    row_words: Vec<u64>,
    bits: BitPage,
}

impl Binarizer {
    /// A binarizer for a normalized page of the given shape and resolution.
    pub(crate) fn new(width: usize, height: usize, dpi: u32) -> Self {
        let radius = ((RADIUS_AT_TARGET * dpi + 150) / 300).max(2) as usize;
        let ring_rows = 2 * radius + 2;
        let bits = BitPage::with_rows(width, height);
        Self {
            width,
            height,
            radius,
            k: SENSITIVITY_Q16,
            ring_rows,
            ring: vec![0; ring_rows * width],
            sums: vec![0; width],
            squares: vec![0; width],
            received: 0,
            emitted: 0,
            row_words: vec![0; bits.words_per_row()],
            bits,
        }
    }

    /// Takes the next row, whose length is the page width.
    pub(crate) fn push(&mut self, row: &[u8]) {
        if self.received >= self.height || row.len() != self.width {
            return;
        }
        work::add(self.width as u64);
        let slot = self.received % self.ring_rows * self.width;
        self.ring[slot..slot + self.width].copy_from_slice(row);
        for ((sum, square), &value) in self.sums.iter_mut().zip(&mut self.squares).zip(row) {
            *sum += u32::from(value);
            *square += u64::from(value) * u64::from(value);
        }
        self.received += 1;
        let ready = if self.received == self.height {
            self.height
        } else {
            self.received.saturating_sub(self.radius)
        };
        while self.emitted < ready {
            self.emit();
        }
    }

    /// The page, once every row has been pushed.
    pub(crate) fn finish(self) -> BitPage {
        self.bits
    }

    fn emit(&mut self) {
        let y = self.emitted;
        let (width, radius) = (self.width, self.radius);
        if y > radius {
            let slot = (y - radius - 1) % self.ring_rows * width;
            let leaving = &self.ring[slot..slot + width];
            for ((sum, square), &value) in self.sums.iter_mut().zip(&mut self.squares).zip(leaving)
            {
                *sum -= u32::from(value);
                *square -= u64::from(value) * u64::from(value);
            }
        }
        let rows = (self.height - 1).min(y + radius) + 1 - y.saturating_sub(radius);
        let slot = y % self.ring_rows * width;
        let pixels = &self.ring[slot..slot + width];
        let mut sum: u64 = self.sums[..=radius.min(width - 1)]
            .iter()
            .map(|&s| u64::from(s))
            .sum();
        let mut squares: u64 = self.squares[..=radius.min(width - 1)].iter().sum();
        self.row_words.fill(0);
        for (x, &pixel) in pixels.iter().enumerate() {
            let columns = (x + radius).min(width - 1) + 1 - x.saturating_sub(radius);
            if is_ink(pixel, sum, squares, (columns * rows) as u64, self.k) {
                self.row_words[x / 64] |= 1 << (x % 64);
            }
            if x + radius + 1 < width {
                sum += u64::from(self.sums[x + radius + 1]);
                squares += self.squares[x + radius + 1];
            }
            if x >= radius {
                sum -= u64::from(self.sums[x - radius]);
                squares -= self.squares[x - radius];
            }
        }
        self.bits.push_row(&self.row_words);
        self.emitted += 1;
    }
}

#[cfg(test)]
#[path = "binarize.test.rs"]
mod tests;
