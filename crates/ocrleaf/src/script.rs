/// How a character takes part in the spacing of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A Hangul syllable, which Korean puts spaces between and which is drawn from several pieces.
    Hangul,
    /// A Han character, a kana, or a CJK or full-width symbol, which are never spaced from each
    /// other inside a run.
    Ideographic,
    /// Every other character, such as Latin letters, digits, and ASCII punctuation.
    Latin,
}

impl Kind {
    /// The position of the kind in a table with one slot for each.
    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// The kind of a character, from its Unicode block.
pub(crate) fn kind_of(c: char) -> Kind {
    match c as u32 {
        0xAC00..=0xD7A3 => Kind::Hangul,
        0x2E80..=0x2FDF
        | 0x3000..=0x303F
        | 0x3040..=0x30FF
        | 0x31F0..=0x31FF
        | 0x3200..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x2FA1F => Kind::Ideographic,
        _ => Kind::Latin,
    }
}

#[cfg(test)]
#[path = "script.test.rs"]
mod tests;
