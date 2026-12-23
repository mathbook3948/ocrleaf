use crate::bigram_file::chars_hash;
use crate::features::FEATURE_DIM;
use crate::template_file::TemplateError;
use crate::template_file::Templates;
use crate::template_file::read_u32;
use crate::work;

/// The bytes that open a pair file.
pub const MAGIC: [u8; 8] = *b"OCRLPAR\x02";
/// The length of the fixed header.
pub const HEADER_LEN: usize = 24;
const ENTRY_HEAD: usize = 16;
const WEIGHT_BITS: usize = 4;
const WEIGHTS_PER_BYTE: usize = 8 / WEIGHT_BITS;
#[cfg(any(test, feature = "build"))]
/// The largest size of a stored weight, which four bits hold with its sign.
pub const WEIGHT_PEAK: i8 = 7;
const SCALE_SHIFT: u32 = 16;

/// The look-alike pairs of a template file, each with the direction of the projected feature
/// space that tells its two classes apart, read in place.
#[derive(Clone, Copy, Debug)]
pub struct Pairs<'a> {
    dim: usize,
    entries: &'a [u8],
}

/// One look-alike pair as the pair builder hands it to `serialize`.
#[cfg(any(test, feature = "build"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    /// The class that a score above the threshold chooses, the lower of the two.
    pub first: u32,
    /// The class that a score at or below the threshold chooses.
    pub second: u32,
    /// The score between the two classes.
    pub threshold: i32,
    /// How far apart one step of the score sets the distances of the two classes, in units of
    /// the recognizer distance times 65536.
    pub scale: u32,
    /// One weight for each projected dimension, no larger than `WEIGHT_PEAK` either way.
    pub weights: Vec<i8>,
}

/// What a stored pair makes of a glyph: the class it reads and the class it does not, and how
/// much farther the second lies than the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    /// The class the pair reads.
    pub winner: u32,
    /// The other class of the pair.
    pub loser: u32,
    /// The distance the loser lies beyond the winner.
    pub gap: u32,
}

impl<'a> Pairs<'a> {
    /// No pairs at all, which leaves every ranking to the templates alone.
    pub const EMPTY: Pairs<'static> = Pairs {
        dim: 0,
        entries: &[],
    };

    /// Reads a pair file without copying it, and refuses one that was not built for the given
    /// templates, whose characters and projection its directions belong to.
    pub fn parse(bytes: &'a [u8], templates: &Templates) -> Result<Self, TemplateError> {
        if bytes.len() < HEADER_LEN || bytes[..8] != MAGIC {
            return Err(TemplateError::Header);
        }
        let count = read_u32(bytes, 8) as usize;
        let dim = templates.dim_full;
        if read_u32(bytes, 12) as usize != dim {
            return Err(TemplateError::Dimensions);
        }
        let chars = templates.chars();
        if read_u32(bytes, 16) != chars_hash(chars)
            || read_u32(bytes, 20) != projection_hash(templates)
        {
            return Err(TemplateError::Layout);
        }
        let entries = &bytes[HEADER_LEN..];
        if count.checked_mul(entry_len(dim)) != Some(entries.len()) {
            return Err(TemplateError::Layout);
        }
        let pairs = Self { dim, entries };
        let classes = chars.chars().count() as u32;
        let mut last = None;
        for index in 0..count {
            let (first, second) = pairs.classes_at(index);
            if first >= second || second >= classes || last >= Some((first, second)) {
                return Err(TemplateError::Range);
            }
            last = Some((first, second));
        }
        Ok(pairs)
    }

    fn len(&self) -> usize {
        if self.dim == 0 {
            0
        } else {
            self.entries.len() / entry_len(self.dim)
        }
    }

    fn entry(&self, index: usize) -> &'a [u8] {
        let width = entry_len(self.dim);
        &self.entries[index * width..(index + 1) * width]
    }

    fn classes_at(&self, index: usize) -> (u32, u32) {
        let entry = self.entry(index);
        (read_u32(entry, 0), read_u32(entry, 4))
    }

    /// What the stored pair of the two classes makes of the projected feature, or `None` when
    /// they form no stored pair.
    pub fn judge(&self, one: u32, other: u32, projected: &[i16]) -> Option<Verdict> {
        let wanted = (one.min(other), one.max(other));
        let mut low = 0;
        let mut high = self.len();
        while low < high {
            work::add(1);
            let middle = (low + high) / 2;
            if self.classes_at(middle) < wanted {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if low == self.len() || self.classes_at(low) != wanted {
            return None;
        }
        let entry = self.entry(low);
        work::add(self.dim as u64);
        let threshold = i64::from(read_u32(entry, 8) as i32);
        let scale = i64::from(read_u32(entry, 12));
        let stored = &entry[ENTRY_HEAD..];
        let score: i64 = projected
            .iter()
            .take(self.dim)
            .enumerate()
            .map(|(at, &value)| i64::from(weight_at(stored, at)) * i64::from(value))
            .sum();
        let margin = score - threshold;
        let (winner, loser) = if margin > 0 {
            wanted
        } else {
            (wanted.1, wanted.0)
        };
        let gap = margin.saturating_abs().saturating_mul(scale) >> SCALE_SHIFT;
        Some(Verdict {
            winner,
            loser,
            gap: gap.min(i64::from(u32::MAX / 2)) as u32,
        })
    }
}

fn entry_len(dim: usize) -> usize {
    ENTRY_HEAD + dim.div_ceil(WEIGHTS_PER_BYTE)
}

fn weight_at(stored: &[u8], at: usize) -> i8 {
    let shift = WEIGHT_BITS * (at % WEIGHTS_PER_BYTE);
    let low = (stored[at / WEIGHTS_PER_BYTE] >> shift) << (8 - WEIGHT_BITS);
    (low as i8) >> (8 - WEIGHT_BITS)
}

/// A hash of the projection of a template file, so that a pair file is refused next to templates
/// whose projected space its directions do not belong to.
pub fn projection_hash(templates: &Templates) -> u32 {
    (0..templates.dim_full)
        .flat_map(|row| templates.projection_row(row).iter().take(FEATURE_DIM))
        .fold(0x811C_9DC5u32, |hash, &byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        })
}

#[cfg(any(test, feature = "build"))]
/// Writes a pair file for the given templates. The pairs must come sorted by their classes, and
/// each must hold one weight for each projected dimension of the templates. A weight is stored
/// in four bits, and one past `WEIGHT_PEAK` is held to it.
pub fn serialize(pairs: &[Pair], templates: &Templates) -> Vec<u8> {
    let dim = templates.dim_full;
    let mut bytes = Vec::with_capacity(HEADER_LEN + pairs.len() * entry_len(dim));
    bytes.extend_from_slice(&MAGIC);
    let fields = [
        pairs.len() as u32,
        dim as u32,
        chars_hash(templates.chars()),
        projection_hash(templates),
    ];
    for field in fields {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    for pair in pairs {
        bytes.extend_from_slice(&pair.first.to_le_bytes());
        bytes.extend_from_slice(&pair.second.to_le_bytes());
        bytes.extend_from_slice(&pair.threshold.to_le_bytes());
        bytes.extend_from_slice(&pair.scale.to_le_bytes());
        bytes.extend(pair.weights.chunks(WEIGHTS_PER_BYTE).map(|chunk| {
            chunk.iter().enumerate().fold(0u8, |byte, (at, &weight)| {
                let held = weight.clamp(-WEIGHT_PEAK, WEIGHT_PEAK) as u8;
                byte | ((held & 0x0F) << (WEIGHT_BITS * at))
            })
        }));
    }
    bytes
}

#[cfg(test)]
#[path = "pair_file.test.rs"]
mod tests;
