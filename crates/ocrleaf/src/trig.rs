const PI_Q30: i64 = 3_373_259_426;
const ONE_Q30: i64 = 1 << 30;

/// The sine and cosine of an angle in thousandths of a degree, from -90000 to 90000, in Q16
/// fixed point, where 65536 is one. They come from a Taylor series in integer arithmetic only,
/// so every platform gets the same bits.
pub(crate) fn sin_cos_q16(milli_degrees: i32) -> (i32, i32) {
    let negative = milli_degrees < 0;
    let angle = i64::from(milli_degrees.unsigned_abs().min(90_000));
    let x = angle * PI_Q30 / 180_000;
    let square = (x * x) >> 30;
    let mut sin = x;
    let mut sin_term = x;
    let mut cos = ONE_Q30;
    let mut cos_term = ONE_Q30;
    for n in 1..=9i64 {
        cos_term = -((cos_term * square) >> 30) / ((2 * n - 1) * (2 * n));
        cos += cos_term;
        sin_term = -((sin_term * square) >> 30) / ((2 * n) * (2 * n + 1));
        sin += sin_term;
    }
    let to_q16 = |value: i64| ((value + (1 << 13)) >> 14) as i32;
    let sin = to_q16(sin);
    (if negative { -sin } else { sin }, to_q16(cos))
}

/// The whole of a frame pixel in the shares that `Frame::page_cover` gives.
pub(crate) const COVER_FULL: i64 = 1 << 20;

/// The turn that takes the image frame to the frame whose horizontal axis follows the text.
///
/// The angle is the direction of a text baseline measured on screen, with y growing downward, so
/// a positive angle means the baseline runs down to the right. That is the clockwise turn the
/// corpus applies for a positive `Rotate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    pub(crate) milli_degrees: i32,
    sin: i32,
    cos: i32,
    quarter: u8,
}

impl Frame {
    pub(crate) fn new(milli_degrees: i32) -> Self {
        Self::with_quarter(milli_degrees, 0)
    }

    /// A frame for a page that is first turned `quarter` quarter turns clockwise and then by the
    /// angle, which stays mathematical, as a page pixel is only looked up through it.
    pub(crate) fn with_quarter(milli_degrees: i32, quarter: u8) -> Self {
        let (sin, cos) = sin_cos_q16(milli_degrees);
        Self {
            milli_degrees,
            sin,
            cos,
            quarter: quarter % 4,
        }
    }

    pub(crate) fn quarter(&self) -> u8 {
        self.quarter
    }

    fn turned(&self, x: i64, y: i64, width: usize, height: usize) -> (i64, i64) {
        let (w, h) = (width as i64, height as i64);
        match self.quarter {
            0 => (x, y),
            1 => (y, h - 1 - x),
            2 => (w - 1 - x, h - 1 - y),
            _ => (w - 1 - y, x),
        }
    }

    /// The page pixel under the center of a frame pixel, which may lie outside the page.
    pub(crate) fn page_pixel(&self, fx: i64, fy: i64, width: usize, height: usize) -> (i64, i64) {
        let (sin, cos) = (i64::from(self.sin), i64::from(self.cos));
        let x = (cos * (2 * fx + 1) - sin * (2 * fy + 1)).div_euclid(1 << 17);
        let y = (sin * (2 * fx + 1) + cos * (2 * fy + 1)).div_euclid(1 << 17);
        self.turned(x, y, width, height)
    }

    /// The four page pixels around the center of a frame pixel, each with a share in parts of
    /// `COVER_FULL`. The share is the overlap of an unturned square at that center with the page
    /// pixel, an approximation of the overlap of the turned one. Any of them may lie outside the
    /// page.
    pub(crate) fn page_cover(
        &self,
        fx: i64,
        fy: i64,
        width: usize,
        height: usize,
    ) -> [((i64, i64), i64); 4] {
        self.cover_at((2 * fx + 1, 2 * fy + 1), 1, width, height)
    }

    /// The four page pixels around a point of the frame given in quarters of a frame pixel, with
    /// the shares that `page_cover` gives for a pixel centered there. The centers of the four
    /// quarters of frame pixel `fx` lie at `4 * fx + 1` and `4 * fx + 3`.
    pub(crate) fn page_cover_at_quarter(
        &self,
        qx: i64,
        qy: i64,
        width: usize,
        height: usize,
    ) -> [((i64, i64), i64); 4] {
        self.cover_at((qx, qy), 2, width, height)
    }

    fn cover_at(
        &self,
        (ux, uy): (i64, i64),
        halvings: u32,
        width: usize,
        height: usize,
    ) -> [((i64, i64), i64); 4] {
        const SIDE_BITS: u32 = 10;
        const SIDE: i64 = 1 << SIDE_BITS;
        let one_bits = 16 + halvings;
        let one = 1i64 << one_bits;
        let (sin, cos) = (i64::from(self.sin), i64::from(self.cos));
        let cx = cos * ux - sin * uy - one / 2;
        let cy = sin * ux + cos * uy - one / 2;
        let (x, y) = (cx.div_euclid(one), cy.div_euclid(one));
        let shift = one_bits - SIDE_BITS;
        let (right, below) = (cx.rem_euclid(one) >> shift, cy.rem_euclid(one) >> shift);
        let (left, above) = (SIDE - right, SIDE - below);
        [
            (self.turned(x, y, width, height), left * above),
            (self.turned(x + 1, y, width, height), right * above),
            (self.turned(x, y + 1, width, height), left * below),
            (self.turned(x + 1, y + 1, width, height), right * below),
        ]
    }

    pub(crate) fn sin_q16(&self) -> i32 {
        self.sin
    }

    pub(crate) fn cos_q16(&self) -> i32 {
        self.cos
    }

    /// Image coordinates to the deskewed frame, where text lines run along the first axis.
    pub(crate) fn to_frame(self, x: f32, y: f32) -> (f32, f32) {
        let (sin, cos) = (self.sin as f32 / 65536.0, self.cos as f32 / 65536.0);
        (x * cos + y * sin, y * cos - x * sin)
    }

    /// Deskewed frame coordinates back to image coordinates.
    pub(crate) fn to_image(self, x: f32, y: f32) -> (f32, f32) {
        let (sin, cos) = (self.sin as f32 / 65536.0, self.cos as f32 / 65536.0);
        (x * cos - y * sin, x * sin + y * cos)
    }
}

#[cfg(test)]
#[path = "trig.test.rs"]
mod tests;
