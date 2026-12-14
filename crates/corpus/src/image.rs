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
}

#[cfg(test)]
#[path = "image.test.rs"]
mod tests;
