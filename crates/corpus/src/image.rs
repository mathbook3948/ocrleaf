/// An 8-bit grayscale page, row-major, where 0 is black and 255 is white.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrayImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl GrayImage {
    /// A page of one gray level.
    pub fn filled(width: usize, height: usize, level: u8) -> Self {
        Self {
            width,
            height,
            pixels: vec![level; width * height],
        }
    }

    /// The level at a pixel, which must lie inside the page.
    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.pixels[y * self.width + x]
    }

    /// Sets the level at a pixel, which must lie inside the page.
    pub fn set(&mut self, x: usize, y: usize, level: u8) {
        self.pixels[y * self.width + x] = level;
    }

    /// The page as packed rows of one bit a pixel, most significant bit first and each row
    /// padded to a byte, where a pixel darker than the threshold is a zero bit, with the bytes of
    /// one row.
    pub fn packed(&self, threshold: u8) -> (Vec<u8>, usize) {
        let stride = self.width.div_ceil(8);
        let mut rows = vec![0xFFu8; stride * self.height];
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x, y) < threshold {
                    rows[y * stride + x / 8] &= !(0x80 >> (x % 8));
                }
            }
        }
        (rows, stride)
    }
}

#[cfg(test)]
#[path = "image.test.rs"]
mod tests;
