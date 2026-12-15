use crate::shapes::FloatBox;

/// An axis-aligned box in pixels of the input image, where `x1` and `y1` are the edges just
/// past the last pixel, so that the width is `x1 - x0`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Rect {
    /// The left edge.
    pub x0: f32,
    /// The top edge.
    pub y0: f32,
    /// The right edge.
    pub x1: f32,
    /// The bottom edge.
    pub y1: f32,
}

impl From<FloatBox> for Rect {
    fn from(bounds: FloatBox) -> Self {
        Self {
            x0: bounds.x0,
            y0: bounds.y0,
            x1: bounds.x1,
            y1: bounds.y1,
        }
    }
}

/// A word and where it sits on the page.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Word {
    /// The characters of the word. A run of Chinese or Japanese text that has no spaces is one
    /// word.
    pub text: String,
    /// The box of the word in input pixels.
    pub bounds: Rect,
    /// How well the characters of the word match their templates, from 0 for a doubtful word to
    /// 1 for a perfect match. It ranks words against each other and is not a probability.
    pub confidence: f32,
}

/// One line of text.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Line {
    /// The words of the line joined by single spaces.
    pub text: String,
    /// The box of the line in input pixels. It is the box of the line's corners, so it is larger
    /// than the text when the page is skewed.
    pub bounds: Rect,
    /// The words of the line from left to right.
    pub words: Vec<Word>,
}

/// A straight rule, such as a table border or an underline, from one end to the other in input
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Rule {
    /// The x coordinate of the first end.
    pub x0: f32,
    /// The y coordinate of the first end.
    pub y0: f32,
    /// The x coordinate of the second end.
    pub x1: f32,
    /// The y coordinate of the second end.
    pub y1: f32,
}

impl Rule {
    /// Whether the rule runs closer to the x axis than to the y axis.
    pub fn is_horizontal(&self) -> bool {
        (self.x1 - self.x0).abs() >= (self.y1 - self.y0).abs()
    }
}

/// What ocrleaf read from one page.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Text {
    /// The lines of text in reading order. Columns come one after the other, and a line that
    /// held no word above the confidence threshold is left out.
    pub lines: Vec<Line>,
    /// The straight rules found in the page, in no particular order.
    pub rules: Vec<Rule>,
    /// The clockwise turn in degrees that makes the page upright, which is 0, 90, 180, or 270.
    pub rotation: u16,
    /// The tilt of the text lines in degrees, measured on the page after it is turned upright
    /// and within -45 to 45. A positive angle means the lines run down to the right. A page that
    /// is not skewed has an angle near 0.
    pub skew: f32,
}

impl Text {
    /// The text of every line, one line to a row, in reading order.
    pub fn to_plain_string(&self) -> String {
        let lines: Vec<&str> = self.lines.iter().map(|line| line.text.as_str()).collect();
        lines.join("\n")
    }
}

#[cfg(test)]
#[path = "text.test.rs"]
mod tests;
