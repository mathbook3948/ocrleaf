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

/// A table on the page, with its cells rebuilt into rows and columns.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Table {
    /// The box of the table in input pixels, from its first rule to its last, or around its
    /// lines when it has no rules.
    pub bounds: Rect,
    /// The indices in `Text::lines` of the lines the cells were read from, in reading order.
    pub lines: Vec<usize>,
    /// The text of the cells, row by row from the top, each row with one cell per column from
    /// the left. Every row has the same number of cells, and a cell with no text is empty.
    pub rows: Vec<Vec<String>>,
}

impl Table {
    fn to_markdown(&self) -> String {
        let cell = |text: &str| text.replace('\\', "\\\\").replace('|', "\\|");
        let row = |cells: &[String]| {
            let cells: Vec<String> = cells.iter().map(|text| cell(text)).collect();
            format!("| {} |", cells.join(" | "))
        };
        let mut out = Vec::with_capacity(self.rows.len() + 1);
        if let Some((head, body)) = self.rows.split_first() {
            out.push(row(head));
            out.push(format!("|{}", " --- |".repeat(head.len())));
            out.extend(body.iter().map(|cells| row(cells)));
        }
        out.join("\n")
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
    /// The tables found in the page, in the reading order of their first lines.
    pub tables: Vec<Table>,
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

    /// The text of the page as Markdown: every line in reading order, one to a row, except that
    /// the lines of a table give way to the table itself, its first row as the header and a
    /// blank row before and after it, where its first line would be. The lines outside tables
    /// pass through as they were read, so a line that starts with `#` or `1.` keeps its meaning
    /// in Markdown.
    pub fn to_markdown(&self) -> String {
        let mut owner: Vec<Option<usize>> = vec![None; self.lines.len()];
        for (index, table) in self.tables.iter().enumerate() {
            for &at in &table.lines {
                if let Some(slot) = owner.get_mut(at) {
                    *slot = Some(index);
                }
            }
        }
        let mut out: Vec<String> = Vec::with_capacity(self.lines.len());
        let mut after_table = false;
        for (at, line) in self.lines.iter().enumerate() {
            match owner[at] {
                Some(index) if self.tables[index].lines.first() == Some(&at) => {
                    if !out.is_empty() && !after_table {
                        out.push(String::new());
                    }
                    out.push(self.tables[index].to_markdown());
                    out.push(String::new());
                    after_table = true;
                }
                Some(_) => {}
                None => {
                    out.push(line.text.clone());
                    after_table = false;
                }
            }
        }
        if after_table {
            out.pop();
        }
        out.join("\n")
    }
}

#[cfg(test)]
#[path = "text.test.rs"]
mod tests;
