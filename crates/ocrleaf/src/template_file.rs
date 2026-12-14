use crate::features::FEATURE_DIM;

/// The bytes that open a template file.
pub const MAGIC: [u8; 8] = *b"OCRLTPL\x02";
/// How many classes one entry of the character index spans.
pub const INDEX_SPAN: usize = 256;
/// The length of the fixed header.
pub const HEADER_LEN: usize = 72;
/// The bytes one class takes in the statistics section.
pub const STATS_LEN: usize = 6;

/// Why a template file could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateError {
    /// The file does not start with the magic bytes or is shorter than its header.
    Header,
    /// The dimensions in the header do not match this engine.
    Dimensions,
    /// A section is cut short or the character list does not match the class count.
    Layout,
}

/// The size and position of a class relative to the em of its line, in thousandths of an em.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClassShape {
    /// The height of the ink box.
    pub height: i16,
    /// The height of the center of the ink box above the baseline.
    pub offset: i16,
    /// The width of the ink box.
    pub width: i16,
}

/// The weights that decide how a line context and the prior on rare look-alikes move the ranking,
/// which start from `Params::default()` when the template builder tunes them.
/// The template builder chooses them on held-out fonts, and the template file carries them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    /// The weight of the height of the ink box against the class, per squared tolerance.
    pub height_weight: u32,
    /// The weight of the vertical offset from the baseline against the class.
    pub offset_weight: u32,
    /// The weight of the width of the ink box against the class.
    pub width_weight: u32,
    /// The disagreement with a class shape, in thousandths of an em, that counts as one unit.
    pub tolerance_milli: u32,
    /// The penalty of a rare look-alike such as a fullwidth letter, in squared standard deviations.
    pub rare_penalty: u32,
    /// The smallest em the calibration tries, as a percentage of the typical glyph height.
    pub em_start_percent: u32,
    /// The distance between two ems of the calibration grid, in percent of the typical height.
    pub em_step_percent: u32,
    /// How many of the best shape candidates of a glyph the calibration scores.
    pub candidates: u32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            height_weight: 30,
            offset_weight: 30,
            width_weight: 10,
            tolerance_milli: 120,
            rare_penalty: 80,
            em_start_percent: 100,
            em_step_percent: 10,
            candidates: 5,
        }
    }
}

impl Params {
    #[cfg(any(feature = "build", test))]
    fn fields(&self) -> [u32; 8] {
        [
            self.height_weight,
            self.offset_weight,
            self.width_weight,
            self.tolerance_milli,
            self.rare_penalty,
            self.em_start_percent,
            self.em_step_percent,
            self.candidates,
        ]
    }
}

/// The parsed view of a template file, borrowing the bytes it was read from.
#[derive(Clone, Copy, Debug)]
pub struct Templates<'a> {
    /// The number of classes.
    pub classes: usize,
    /// The length of the full projection.
    pub dim_full: usize,
    /// The length of the coarse projection, which is the start of the full one.
    pub dim_coarse: usize,
    /// Multiplier that brings a projected sum to the unit of the centroids.
    pub multiplier: i64,
    /// The right shift that goes with the multiplier.
    pub shift: u32,
    /// Units of the centroids that make one within-class standard deviation, times 256.
    pub unit_x256: u32,
    /// The weights of the line context and of the prior on rare look-alikes.
    pub params: Params,
    chars: &'a str,
    index: &'a [u8],
    projection: &'a [u8],
    coarse: &'a [u8],
    fine: &'a [u8],
    stats: &'a [u8],
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

impl<'a> Templates<'a> {
    /// Reads the sections of a template file without copying them.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, TemplateError> {
        if bytes.len() < HEADER_LEN || bytes[..8] != MAGIC {
            return Err(TemplateError::Header);
        }
        let field = |n: usize| read_u32(bytes, 8 + 4 * n);
        if field(0) as usize != FEATURE_DIM {
            return Err(TemplateError::Dimensions);
        }
        let dim_full = field(1) as usize;
        let dim_coarse = field(2) as usize;
        let classes = field(3) as usize;
        let chars_len = field(4) as usize;
        if dim_coarse == 0 || dim_coarse > dim_full || classes == 0 {
            return Err(TemplateError::Dimensions);
        }
        let params = Params {
            height_weight: field(8),
            offset_weight: field(9),
            width_weight: field(10),
            tolerance_milli: field(11),
            rare_penalty: field(12),
            em_start_percent: field(13),
            em_step_percent: field(14),
            candidates: field(15),
        };
        if params.tolerance_milli == 0 || params.em_step_percent == 0 || params.candidates == 0 {
            return Err(TemplateError::Dimensions);
        }
        let index_len = (classes.div_ceil(INDEX_SPAN) + 1) * 4;
        let sizes = [
            chars_len,
            index_len,
            dim_full * FEATURE_DIM,
            classes * dim_coarse,
            classes * (dim_full - dim_coarse),
            classes * STATS_LEN,
        ];
        let mut sections: [&[u8]; 6] = [&[]; 6];
        let mut at = HEADER_LEN;
        for (slot, size) in sections.iter_mut().zip(sizes) {
            let end = at.checked_add(size).ok_or(TemplateError::Layout)?;
            *slot = bytes.get(at..end).ok_or(TemplateError::Layout)?;
            at = end;
        }
        if at != bytes.len() {
            return Err(TemplateError::Layout);
        }
        let chars = std::str::from_utf8(sections[0]).map_err(|_| TemplateError::Layout)?;
        if chars.chars().count() != classes {
            return Err(TemplateError::Layout);
        }
        Ok(Self {
            classes,
            dim_full,
            dim_coarse,
            multiplier: i64::from(field(5) as i32),
            shift: field(6),
            unit_x256: field(7),
            params,
            chars,
            index: sections[1],
            projection: sections[2],
            coarse: sections[3],
            fine: sections[4],
            stats: sections[5],
        })
    }

    /// One row of the projection matrix, as two's complement bytes.
    pub fn projection_row(&self, row: usize) -> &'a [u8] {
        &self.projection[row * FEATURE_DIM..(row + 1) * FEATURE_DIM]
    }

    /// The coarse part of a class centroid, as two's complement bytes.
    pub fn coarse(&self, class: usize) -> &'a [u8] {
        &self.coarse[class * self.dim_coarse..(class + 1) * self.dim_coarse]
    }

    /// The part of a class centroid after the coarse part, as two's complement bytes.
    pub fn fine(&self, class: usize) -> &'a [u8] {
        let width = self.dim_full - self.dim_coarse;
        &self.fine[class * width..(class + 1) * width]
    }

    /// All coarse centroids one after another.
    pub fn coarse_all(&self) -> &'a [u8] {
        self.coarse
    }

    /// The character of a class.
    pub fn char_of(&self, class: usize) -> char {
        let start = read_u32(self.index, 4 * (class / INDEX_SPAN)) as usize;
        self.chars[start..]
            .chars()
            .nth(class % INDEX_SPAN)
            .unwrap_or('\u{FFFD}')
    }

    /// Every character in class order.
    pub fn chars(&self) -> &'a str {
        self.chars
    }

    /// The first class whose character is not below the given one.
    pub fn lower_bound(&self, wanted: char) -> usize {
        let (mut low, mut high) = (0, self.classes);
        while low < high {
            let middle = (low + high) / 2;
            if self.char_of(middle) < wanted {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    /// The class of a character, by search over the sorted list.
    pub fn class_of(&self, wanted: char) -> Option<usize> {
        let (mut low, mut high) = (0, self.classes);
        while low < high {
            let middle = (low + high) / 2;
            match self.char_of(middle).cmp(&wanted) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
                std::cmp::Ordering::Equal => return Some(middle),
            }
        }
        None
    }

    /// The size and position statistics of a class.
    pub fn shape(&self, class: usize) -> ClassShape {
        let row = &self.stats[class * STATS_LEN..(class + 1) * STATS_LEN];
        let value = |n: usize| i16::from_le_bytes([row[2 * n], row[2 * n + 1]]);
        ClassShape {
            height: value(0),
            offset: value(1),
            width: value(2),
        }
    }
}

/// Everything a template file holds, in the form the builder produces it.
#[cfg(any(feature = "build", test))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TemplateData {
    /// The classes' characters, sorted and without duplicates.
    pub chars: Vec<char>,
    /// The length of the full projection.
    pub dim_full: usize,
    /// The length of the coarse projection.
    pub dim_coarse: usize,
    /// Multiplier that brings a projected sum to the unit of the centroids.
    pub multiplier: i32,
    /// The right shift that goes with the multiplier.
    pub shift: u32,
    /// Units of the centroids that make one within-class standard deviation, times 256.
    pub unit_x256: u32,
    /// The weights of the line context and of the prior on rare look-alikes.
    pub params: Params,
    /// Row-major projection, `dim_full` rows of `FEATURE_DIM` values.
    pub projection: Vec<i8>,
    /// Row-major centroids, one row of `dim_full` values per class.
    pub centroids: Vec<i8>,
    /// The size and position of every class.
    pub shapes: Vec<ClassShape>,
}

/// Writes the bytes of a template file. The same data always gives the same bytes.
#[cfg(any(feature = "build", test))]
pub fn serialize(data: &TemplateData) -> Vec<u8> {
    let classes = data.chars.len();
    let text: String = data.chars.iter().collect();
    let mut index = Vec::new();
    let mut offset = 0usize;
    for (position, c) in data.chars.iter().enumerate() {
        if position % INDEX_SPAN == 0 {
            index.extend_from_slice(&(offset as u32).to_le_bytes());
        }
        offset += c.len_utf8();
    }
    index.extend_from_slice(&(offset as u32).to_le_bytes());
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC);
    for value in [
        FEATURE_DIM as u32,
        data.dim_full as u32,
        data.dim_coarse as u32,
        classes as u32,
        text.len() as u32,
        data.multiplier as u32,
        data.shift,
        data.unit_x256,
    ]
    .into_iter()
    .chain(data.params.fields())
    {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(&index);
    out.extend(data.projection.iter().map(|&v| v as u8));
    for class in 0..classes {
        let row = &data.centroids[class * data.dim_full..(class + 1) * data.dim_full];
        out.extend(row[..data.dim_coarse].iter().map(|&v| v as u8));
    }
    for class in 0..classes {
        let row = &data.centroids[class * data.dim_full..(class + 1) * data.dim_full];
        out.extend(row[data.dim_coarse..].iter().map(|&v| v as u8));
    }
    for shape in &data.shapes {
        for value in [shape.height, shape.offset, shape.width] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
#[path = "template_file.test.rs"]
mod tests;
