use crate::template_file::read_u32;

/// The bytes that open a bigram file.
pub const MAGIC: [u8; 8] = *b"OCRLBGM\x06";
/// The length of the fixed header.
pub const HEADER_LEN: usize = 68;
#[cfg(any(feature = "build", test))]
const PARAMS_AT: usize = 8 + 4 * 4;
/// The most classes a bigram file may hold, which matches the template file.
pub const MAX_CLASSES: usize = 0x11_0000;
/// The fewest cells a table may hold, as a power of two.
pub const MIN_TABLE_BITS: u32 = 8;
/// The most cells a table may hold, as a power of two.
pub const MAX_TABLE_BITS: u32 = 26;
/// The largest cost of a step or a backoff, in sixteenths of a bit.
pub const MAX_COST: u32 = 255;
/// The largest value of any weight that the decoder reads from the file.
pub const MAX_WEIGHT: u32 = 1 << 20;

/// Why a bigram file could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BigramError {
    /// The file does not start with the magic bytes or is shorter than its header.
    Header,
    /// A section is cut short or the file has bytes after its last section.
    Layout,
    /// A number lies outside the range the decoder is built for.
    Range,
    /// The file was built for another character list than the templates in use.
    Classes,
}

/// What the decoder weighs, in sixteenths of the squared standard deviation of a class distance,
/// which the bigram builder chooses on held-out fonts and the file carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeParams {
    /// The cost of one bit of the language model.
    pub lambda: u32,
    /// The distance above which an edge is not a character.
    pub reject: u32,
    /// The percentage of the typical distance of a glyph of its line that a character read with
    /// the language model gets back. The model charges every character, so without it a reading
    /// of fewer characters wins, as one wide glyph over two letters.
    pub relief: u32,
    /// The cost of an inner gap of an edge, per squared line height.
    pub inner_gap: u32,
    /// The cost of an edge wider than a character, per squared line height.
    pub wide: u32,
    /// The cost of a gap that disagrees with the word threshold, per threshold.
    pub space_gain: u32,
    /// The cost of an edge that stands for noise instead of a character.
    pub junk: u32,
    /// The cost of every primitive an edge holds beyond its first in a reading by shape alone,
    /// which settles between one edge over several pieces and one edge for each piece.
    pub join: u32,
    /// The cost of one bit of how unlikely the script of a character is in its line.
    pub script: u32,
    /// The cost of a class that the corpus never showed, which is about as likely a stand-in for
    /// a glyph that was cut wrong as it is a real character.
    pub unseen: u32,
    /// What `join` is in a reading with the language model, where the relief already favours
    /// one edge for each piece.
    pub model_join: u32,
}

impl Default for DecodeParams {
    fn default() -> Self {
        Self {
            lambda: 16,
            reject: 4000,
            relief: 0,
            inner_gap: 400,
            wide: 400,
            space_gain: 64,
            junk: 0,
            join: 0,
            script: 0,
            unseen: 0,
            model_join: 0,
        }
    }
}

impl DecodeParams {
    fn in_range(&self) -> bool {
        self.fields().iter().all(|&field| field <= MAX_WEIGHT)
    }

    pub(crate) fn fields(&self) -> [u32; 11] {
        [
            self.lambda,
            self.reject,
            self.relief,
            self.inner_gap,
            self.wide,
            self.space_gain,
            self.junk,
            self.join,
            self.script,
            self.unseen,
            self.model_join,
        ]
    }
}

/// The parsed view of a bigram file, borrowing the bytes it was read from.
#[derive(Clone, Copy, Debug)]
pub struct Bigrams<'a> {
    /// The number of classes. The space token comes after the last class.
    pub classes: usize,
    /// The weights of the decoder.
    pub params: DecodeParams,
    step: u32,
    bits: u32,
    unigrams: &'a [u8],
    backoffs: &'a [u8],
    cells: &'a [u8],
}

/// A hash of the character list that a bigram file is built for, so that it is refused next to
/// templates with other classes.
pub fn chars_hash(chars: &str) -> u32 {
    chars.bytes().fold(0x811C_9DC5u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// The cell and the fingerprint that the pair of tokens `first`, `second` hashes to.
pub fn slot(first: u32, second: u32, bits: u32) -> (usize, u16) {
    let mixed = u64::from(first).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(second).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    let hash = mixed.wrapping_mul(0x1656_67B1_9E37_79F9);
    (
        (hash >> (64 - bits)) as usize,
        ((hash >> 16) & 0xFFF) as u16,
    )
}

impl<'a> Bigrams<'a> {
    /// The weights of the decoder in a bigram file, whatever character list it was built for, so
    /// that a file rebuilt for other characters keeps them.
    pub fn params_of(bytes: &[u8]) -> Result<DecodeParams, BigramError> {
        if bytes.len() < HEADER_LEN || bytes[..8] != MAGIC {
            return Err(BigramError::Header);
        }
        let field = |n: usize| read_u32(bytes, 8 + 4 * n);
        let params = DecodeParams {
            lambda: field(4),
            reject: field(5),
            relief: field(6),
            inner_gap: field(7),
            wide: field(8),
            space_gain: field(9),
            junk: field(10),
            join: field(11),
            script: field(12),
            unseen: field(13),
            model_join: field(14),
        };
        if params.in_range() {
            Ok(params)
        } else {
            Err(BigramError::Range)
        }
    }

    /// Reads the sections of a bigram file without copying them, and refuses a file that was not
    /// built for the given character list.
    pub fn parse(bytes: &'a [u8], chars: &str) -> Result<Self, BigramError> {
        if bytes.len() < HEADER_LEN || bytes[..8] != MAGIC {
            return Err(BigramError::Header);
        }
        let field = |n: usize| read_u32(bytes, 8 + 4 * n);
        let classes = field(0) as usize;
        if classes == 0 || classes > MAX_CLASSES {
            return Err(BigramError::Range);
        }
        if field(1) != chars_hash(chars) || chars.chars().count() != classes {
            return Err(BigramError::Classes);
        }
        let bits = field(2);
        let step = field(3);
        let params = Self::params_of(bytes)?;
        if !(MIN_TABLE_BITS..=MAX_TABLE_BITS).contains(&bits) || !(1..=MAX_COST).contains(&step) {
            return Err(BigramError::Range);
        }
        let unigram_end = HEADER_LEN
            .checked_add(classes + 1)
            .ok_or(BigramError::Layout)?;
        let backoff_end = unigram_end
            .checked_add(classes + 1)
            .ok_or(BigramError::Layout)?;
        let cell_end = backoff_end
            .checked_add(2usize << bits)
            .ok_or(BigramError::Layout)?;
        if cell_end != bytes.len() {
            return Err(BigramError::Layout);
        }
        Ok(Self {
            classes,
            params,
            step,
            bits,
            unigrams: &bytes[HEADER_LEN..unigram_end],
            backoffs: &bytes[unigram_end..backoff_end],
            cells: &bytes[backoff_end..],
        })
    }

    /// The token of a space, which comes after the last class.
    pub fn space(&self) -> u32 {
        self.classes as u32
    }

    /// The cost of the token `second` after the token `first`, in sixteenths of a bit. A pair that
    /// the table does not hold costs the unigram cost of the second token plus what leaving the
    /// table costs after the first. Tokens past the space token count as the space token.
    pub fn cost(&self, first: u32, second: u32) -> u32 {
        let space = self.space();
        let (first, second) = (first.min(space), second.min(space));
        let (cell, fingerprint) = slot(first, second, self.bits);
        let stored = u16::from_le_bytes([self.cells[2 * cell], self.cells[2 * cell + 1]]);
        if stored != 0 && stored >> 4 == fingerprint && stored & 15 != 0 {
            return u32::from(stored & 15) * self.step;
        }
        u32::from(self.unigrams[second as usize]) + u32::from(self.backoffs[first as usize])
    }

    /// Whether the corpus never showed the class, which is the largest cost a class can have.
    pub fn is_unseen(&self, class: u32) -> bool {
        u32::from(self.unigrams[class.min(self.space()) as usize]) >= MAX_COST
    }

    #[cfg(any(test, feature = "build"))]
    /// The cost of a token without any context.
    pub fn unigram_cost(&self, token: u32) -> u32 {
        u32::from(self.unigrams[token.min(self.space()) as usize])
    }
}

/// The bytes of a bigram file with the weights of the decoder replaced by `params`, everything
/// else kept, for the character list `chars` it was built for.
#[cfg(any(feature = "build", test))]
pub fn with_params(
    bytes: &[u8],
    chars: &str,
    params: DecodeParams,
) -> Result<Vec<u8>, BigramError> {
    Bigrams::parse(bytes, chars)?;
    let mut out = bytes.to_vec();
    for (at, field) in params.fields().into_iter().enumerate() {
        let offset = PARAMS_AT + 4 * at;
        out[offset..offset + 4].copy_from_slice(&field.to_le_bytes());
    }
    Bigrams::parse(&out, chars)?;
    Ok(out)
}

/// Everything a bigram file holds, in the form the builder produces it.
#[cfg(any(feature = "build", test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigramData {
    /// The characters of the classes, in class order.
    pub chars: String,
    /// The table size as a power of two.
    pub bits: u32,
    /// The cost one table step stands for.
    pub step: u32,
    /// The weights of the decoder.
    pub params: DecodeParams,
    /// The cost of every class and of the space token, one byte each.
    pub unigrams: Vec<u8>,
    /// The cost of leaving the table after every class and the space token, one byte each.
    pub backoffs: Vec<u8>,
    /// The pairs to store as `(first, second, step count from 1 to 15)`, most valuable first,
    /// where a pair that lands on a taken cell is dropped.
    pub entries: Vec<(u32, u32, u8)>,
}

/// Writes the bytes of a bigram file. The same data always gives the same bytes.
#[cfg(any(feature = "build", test))]
pub fn serialize(data: &BigramData) -> Vec<u8> {
    let classes = data.chars.chars().count();
    let mut cells = vec![0u16; 1usize << data.bits];
    for &(first, second, value) in &data.entries {
        let (cell, fingerprint) = slot(first, second, data.bits);
        if cells[cell] == 0 {
            cells[cell] = fingerprint << 4 | u16::from(value.clamp(1, 15));
        }
    }
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC);
    let head = [
        classes as u32,
        chars_hash(&data.chars),
        data.bits,
        data.step,
    ];
    for value in head.into_iter().chain(data.params.fields()) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&data.unigrams);
    out.extend_from_slice(&data.backoffs);
    for cell in cells {
        out.extend_from_slice(&cell.to_le_bytes());
    }
    out
}

#[cfg(test)]
#[path = "bigram_file.test.rs"]
mod tests;
