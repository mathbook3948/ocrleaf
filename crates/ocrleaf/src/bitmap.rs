/// A packed 1-bit page, where a set bit is ink and bit `x % 64` of word `x / 64` is column `x`.
#[derive(Debug)]
pub(crate) struct BitPage {
    pub(crate) width: usize,
    pub(crate) height: usize,
    words_per_row: usize,
    words: Vec<u64>,
}

impl BitPage {
    /// An empty page that has room for every row, so that pushing rows never reallocates.
    pub(crate) fn with_rows(width: usize, height: usize) -> Self {
        let words_per_row = width.div_ceil(64);
        Self {
            width,
            height,
            words_per_row,
            words: Vec::with_capacity(words_per_row * height),
        }
    }

    pub(crate) fn words_per_row(&self) -> usize {
        self.words_per_row
    }

    /// Appends the next row, given as exactly `words_per_row` words.
    pub(crate) fn push_row(&mut self, row: &[u64]) {
        self.words.extend_from_slice(row);
    }

    /// The number of rows pushed so far.
    pub(crate) fn rows(&self) -> usize {
        self.words
            .len()
            .checked_div(self.words_per_row)
            .unwrap_or(0)
    }

    /// The words of a row that has been pushed.
    pub(crate) fn row(&self, y: usize) -> &[u64] {
        &self.words[y * self.words_per_row..(y + 1) * self.words_per_row]
    }

    /// Whether the pixel is ink, for a pixel inside the page.
    pub(crate) fn get(&self, x: usize, y: usize) -> bool {
        self.row(y)[x / 64] >> (x % 64) & 1 == 1
    }
}
