use crate::features::FEATURE_DIM;
use crate::recognizer::SHORTLIST;

/// The bytes that open a template file.
pub const MAGIC: [u8; 8] = *b"OCRLTPL\x08";
/// How many classes one entry of the character index spans.
pub const INDEX_SPAN: usize = 256;
/// The length of the fixed header.
pub const HEADER_LEN: usize = 80;
#[cfg(any(feature = "build", test))]
const PARAMS_AT: usize = 8 + 4 * 8;
/// The bytes one class takes in the statistics section.
pub const STATS_LEN: usize = 6;
/// The bytes of the reach of one class: its left side and its right side.
pub const REACH_LEN: usize = 2;
/// The sides of one class in the bearing section: its left and its right.
pub const BEARING_LEN: usize = 2;
const BEARING_BYTES: usize = 2;
/// The bytes of one entry of the middle section: its class and the shape of the class.
pub const MIDDLE_LEN: usize = 4 + STATS_LEN;

/// The mean side bearings of every class: the room that the advance of a class leaves on the
/// left of its ink, and then on the right, as the mean over the template fonts, in signed
/// thousandths of an em, two little-endian bytes a side.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bearings<'a> {
    bytes: &'a [u8],
}

impl<'a> Bearings<'a> {
    /// The bearings held in the bytes of a bearing section.
    pub fn over(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    /// The bearing of a class on one side, with 0 for the left and 1 for the right. A class past
    /// the end of the section has none.
    pub fn of(&self, class: usize, side: usize) -> i32 {
        let at = BEARING_BYTES * (BEARING_LEN * class + side);
        self.bytes
            .get(at..at + BEARING_BYTES)
            .map_or(0, |pair| i32::from(i16::from_le_bytes([pair[0], pair[1]])))
    }

    /// How many classes the section holds.
    pub fn classes(&self) -> usize {
        self.bytes.len() / (BEARING_LEN * BEARING_BYTES)
    }
}
/// How many writing systems of Han characters a class is marked with.
pub const SYSTEMS: usize = 3;
/// The most projected dimensions a template file may hold, which sizes the recognizer work area.
pub const MAX_DIM_FULL: usize = 160;
/// The most classes a template file may hold, one per Unicode scalar value.
pub const MAX_CLASSES: usize = 0x11_0000;
/// The most centroids one class holds: the merged one and one for each font style kept apart.
pub const STYLE_SLOTS: usize = 4;
/// The smallest right shift of a projected sum.
pub const MIN_SHIFT: u32 = 1;
/// The largest right shift of a projected sum, with which no step of the projection overflows.
pub const MAX_SHIFT: u32 = 62;
/// The largest unit of the centroids, with which no penalty overflows.
pub const MAX_UNIT_X256: u32 = 1 << 14;
/// The largest weight of a shape term.
pub const MAX_WEIGHT: u32 = 255;
/// The largest tolerance of a shape term, in thousandths of an em.
pub const MAX_TOLERANCE_MILLI: u32 = 1000;
/// The largest penalty of a rare look-alike.
pub const MAX_RARE_PENALTY: u32 = 65535;
/// The largest first em of the calibration grid, in percent.
pub const MAX_EM_START_PERCENT: u32 = 400;
/// The largest step of the calibration grid, in percent.
pub const MAX_EM_STEP_PERCENT: u32 = 50;

/// Why a template file could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateError {
    /// The file does not start with the magic bytes or is shorter than its header.
    Header,
    /// The dimensions in the header do not match this engine.
    Dimensions,
    /// A section is cut short, or the character list or its index does not match the class count.
    Layout,
    /// A number lies outside the range the recognizer is built for.
    Range,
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
    fn in_range(&self) -> bool {
        self.height_weight <= MAX_WEIGHT
            && self.offset_weight <= MAX_WEIGHT
            && self.width_weight <= MAX_WEIGHT
            && (1..=MAX_TOLERANCE_MILLI).contains(&self.tolerance_milli)
            && self.rare_penalty <= MAX_RARE_PENALTY
            && (1..=MAX_EM_START_PERCENT).contains(&self.em_start_percent)
            && (1..=MAX_EM_STEP_PERCENT).contains(&self.em_step_percent)
            && (1..=SHORTLIST as u32).contains(&self.candidates)
    }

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
    /// The number of centroids: one for every class over all of its drawings, and after them one
    /// more for each font style of every class that is kept apart by style.
    pub rows: usize,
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
    bases: &'a [u8],
    reaches: &'a [u8],
    bearings: &'a [u8],
    systems: &'a [u8],
    middles: &'a [u8],
}

fn shape_at(row: &[u8]) -> ClassShape {
    let value = |n: usize| i16::from_le_bytes([row[2 * n], row[2 * n + 1]]);
    ClassShape {
        height: value(0),
        offset: value(1),
        width: value(2),
    }
}

pub(crate) fn read_u32(bytes: &[u8], at: usize) -> u32 {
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
        if dim_coarse == 0
            || dim_coarse > dim_full
            || dim_full > MAX_DIM_FULL
            || classes == 0
            || classes > MAX_CLASSES
        {
            return Err(TemplateError::Dimensions);
        }
        let multiplier = field(5) as i32;
        let (shift, unit_x256) = (field(6), field(7));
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
        let variants = field(16) as usize;
        if variants > (STYLE_SLOTS - 1) * classes {
            return Err(TemplateError::Dimensions);
        }
        let middles = field(17) as usize;
        if middles > classes {
            return Err(TemplateError::Dimensions);
        }
        let rows = classes + variants;
        if multiplier < 1
            || !(MIN_SHIFT..=MAX_SHIFT).contains(&shift)
            || !(1..=MAX_UNIT_X256).contains(&unit_x256)
            || !params.in_range()
        {
            return Err(TemplateError::Range);
        }
        let product = |a: usize, b: usize| a.checked_mul(b).ok_or(TemplateError::Layout);
        let index_len = product(classes.div_ceil(INDEX_SPAN) + 1, 4)?;
        let sizes = [
            chars_len,
            index_len,
            product(dim_full, FEATURE_DIM)?,
            product(rows, dim_coarse)?,
            product(rows, dim_full - dim_coarse)?,
            product(rows, STATS_LEN)?,
            product(variants, 4)?,
            product(classes, REACH_LEN)?,
            product(classes, BEARING_LEN * BEARING_BYTES)?,
            classes,
            product(middles, MIDDLE_LEN)?,
        ];
        let mut sections: [&[u8]; 11] = [&[]; 11];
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
        let index = sections[1];
        let (mut offset, mut count, mut previous) = (0usize, 0usize, None::<char>);
        for (position, c) in chars.chars().enumerate() {
            let strictly_up = previous.is_none_or(|before| before < c);
            let entry_ok = position % INDEX_SPAN != 0
                || read_u32(index, 4 * (position / INDEX_SPAN)) as usize == offset;
            if !strictly_up || !entry_ok {
                return Err(TemplateError::Layout);
            }
            offset += c.len_utf8();
            count += 1;
            previous = Some(c);
        }
        if count != classes || read_u32(index, index_len - 4) as usize != offset {
            return Err(TemplateError::Layout);
        }
        let bases = sections[6];
        let mut last = None;
        let mut run = 0;
        for variant in 0..variants {
            let base = read_u32(bases, 4 * variant) as usize;
            run = if last == Some(base) { run + 1 } else { 1 };
            if base >= classes || last > Some(base) || run >= STYLE_SLOTS {
                return Err(TemplateError::Range);
            }
            last = Some(base);
        }
        if sections[9].iter().any(|&systems| systems >> SYSTEMS != 0) {
            return Err(TemplateError::Range);
        }
        let mut last = None;
        for entry in sections[10].as_chunks::<MIDDLE_LEN>().0 {
            let class = read_u32(entry, 0) as usize;
            if class >= classes || last >= Some(class) {
                return Err(TemplateError::Range);
            }
            last = Some(class);
        }
        Ok(Self {
            classes,
            rows,
            dim_full,
            dim_coarse,
            multiplier: i64::from(multiplier),
            shift,
            unit_x256,
            params,
            chars,
            index,
            projection: sections[2],
            coarse: sections[3],
            fine: sections[4],
            stats: sections[5],
            bases,
            reaches: sections[7],
            bearings: sections[8],
            systems: sections[9],
            middles: sections[10],
        })
    }

    /// The class a centroid stands for.
    pub fn class_of_row(&self, row: usize) -> usize {
        if row < self.classes {
            row
        } else {
            read_u32(self.bases, 4 * (row - self.classes)) as usize
        }
    }

    /// The first centroid of a class after its merged one, by search over the sorted list of them.
    pub fn variant_of(&self, class: usize) -> Option<usize> {
        let (mut low, mut high) = (0, self.rows - self.classes);
        while low < high {
            let middle = (low + high) / 2;
            if (read_u32(self.bases, 4 * middle) as usize) < class {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        (low < self.rows - self.classes && read_u32(self.bases, 4 * low) as usize == class)
            .then_some(self.classes + low)
    }

    /// The centroids of a class after its merged one, which stand one after another in the order
    /// of the styles.
    pub fn variants_of(&self, class: usize) -> impl Iterator<Item = usize> + '_ {
        let first = self.variant_of(class).unwrap_or(self.rows);
        (first..self.rows).take_while(move |&row| self.class_of_row(row) == class)
    }

    /// One row of the projection matrix, as two's complement bytes.
    pub fn projection_row(&self, row: usize) -> &'a [u8] {
        &self.projection[row * FEATURE_DIM..(row + 1) * FEATURE_DIM]
    }

    #[cfg(any(test, feature = "build"))]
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
        self.chars
            .get(start..)
            .and_then(|tail| tail.chars().nth(class % INDEX_SPAN))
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

    #[cfg(any(test, feature = "build"))]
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
        shape_at(&self.stats[class * STATS_LEN..(class + 1) * STATS_LEN])
    }

    /// The size and position of a full-width mark as the fonts draw it that set such marks in
    /// the middle of their cells, which the fonts of traditional Chinese do. `None` for a class
    /// that those fonts draw as every font does.
    pub fn middle(&self, class: usize) -> Option<ClassShape> {
        let entry = |at: usize| &self.middles[at * MIDDLE_LEN..(at + 1) * MIDDLE_LEN];
        let (mut low, mut high) = (0, self.middles.len() / MIDDLE_LEN);
        while low < high {
            let at = low + (high - low) / 2;
            match (read_u32(entry(at), 0) as usize).cmp(&class) {
                std::cmp::Ordering::Less => low = at + 1,
                std::cmp::Ordering::Greater => high = at,
                std::cmp::Ordering::Equal => return Some(shape_at(&entry(at)[4..])),
            }
        }
        None
    }

    /// The reach of every class, `REACH_LEN` bytes each: how far the ink of the class may stand
    /// closer to its left neighbour, and then to its right one, than the ink of a typical letter
    /// does, in thousandths of an em. It is the typical side bearing less the bearing of the
    /// class in the template fonts, with one deviation of that bearing across the fonts added,
    /// and zero for a class whose bearing is never that small.
    pub fn reaches(&self) -> &'a [u8] {
        self.reaches
    }

    /// The mean side bearings of every class.
    pub fn bearings(&self) -> Bearings<'a> {
        Bearings::over(self.bearings)
    }

    /// The writing systems of every class, one byte each: bit 0 for a Han character of
    /// simplified Chinese, bit 1 for one of traditional Chinese, and bit 2 for one of Japanese,
    /// as the character sets GB 2312, Big5, and JIS X 0208 hold it. A kana has the bit of
    /// Japanese alone, and a class that is neither has none.
    pub fn systems(&self) -> &'a [u8] {
        self.systems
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
    /// Row-major centroids, one row of `dim_full` values per class and then one per variant.
    pub centroids: Vec<i8>,
    /// The size and position of every class and then of every variant.
    pub shapes: Vec<ClassShape>,
    /// The class of every variant, ascending. The variants of one class stand in the order of the
    /// styles.
    pub variants: Vec<u32>,
    /// The reach of every class on its left and on its right, in thousandths of an em. A class
    /// past the end of the list has none.
    pub reaches: Vec<[u8; REACH_LEN]>,
    /// The mean side bearing of every class on its left and on its right, in thousandths of an
    /// em. A class past the end of the list has none.
    pub bearings: Vec<[i16; BEARING_LEN]>,
    /// The writing systems of every class, as bits. A class past the end of the list has none.
    pub systems: Vec<u8>,
    /// The classes that the fonts of traditional Chinese set in the middle of their cells, in
    /// ascending order, each with its size and position in those fonts.
    pub middles: Vec<(u32, ClassShape)>,
}

/// The bytes of a template file with its weights replaced by `params`, everything else kept.
#[cfg(any(feature = "build", test))]
pub fn with_params(bytes: &[u8], params: &Params) -> Result<Vec<u8>, TemplateError> {
    Templates::parse(bytes)?;
    let mut out = bytes.to_vec();
    for (at, field) in params.fields().into_iter().enumerate() {
        let offset = PARAMS_AT + 4 * at;
        out[offset..offset + 4].copy_from_slice(&field.to_le_bytes());
    }
    Templates::parse(&out)?;
    Ok(out)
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
    .chain([data.variants.len() as u32, data.middles.len() as u32])
    {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(&index);
    out.extend(data.projection.iter().map(|&v| v as u8));
    let rows = classes + data.variants.len();
    for at in 0..rows {
        let row = &data.centroids[at * data.dim_full..(at + 1) * data.dim_full];
        out.extend(row[..data.dim_coarse].iter().map(|&v| v as u8));
    }
    for at in 0..rows {
        let row = &data.centroids[at * data.dim_full..(at + 1) * data.dim_full];
        out.extend(row[data.dim_coarse..].iter().map(|&v| v as u8));
    }
    for shape in &data.shapes {
        for value in [shape.height, shape.offset, shape.width] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    for base in &data.variants {
        out.extend_from_slice(&base.to_le_bytes());
    }
    for class in 0..classes {
        out.extend_from_slice(&data.reaches.get(class).copied().unwrap_or_default());
    }
    for class in 0..classes {
        let bearing = data.bearings.get(class).copied().unwrap_or_default();
        out.extend(bearing.iter().flat_map(|side| side.to_le_bytes()));
    }
    out.extend((0..classes).map(|class| data.systems.get(class).copied().unwrap_or_default()));
    for (class, shape) in &data.middles {
        out.extend_from_slice(&class.to_le_bytes());
        for value in [shape.height, shape.offset, shape.width] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
#[path = "template_file.test.rs"]
mod tests;
