use crate::template_file::SYSTEMS;

/// How a character takes part in the spacing of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A Hangul syllable, which Korean puts spaces between and which is drawn from several pieces.
    Hangul,
    /// A Han character, a kana, or a CJK or full-width symbol, which are never spaced from each
    /// other inside a run.
    Ideographic,
    /// A full-width form of an ASCII punctuation mark, which stands and is spaced like an
    /// ideographic character but has the shape of its ASCII mark, so that reading one says
    /// nothing about the script of a line or a page.
    WideMark,
    /// A full-width letter, which has the shape of its ASCII letter and is told from it only by
    /// the advance of the cell it stands in.
    WideLetter,
    /// A full-width digit, which has the shape of its ASCII digit and is told from it only by the
    /// advance of the cell it stands in.
    WideDigit,
    /// An ASCII letter, which a full-width letter has the shape of, so that only the advance of
    /// the cell it stands in tells them apart.
    AsciiLetter,
    /// An ASCII digit, which every script uses, so that it takes no side in the script of a line
    /// or a page, and which a full-width digit has the shape of.
    AsciiDigit,
    /// Every other character, such as an accented Latin letter or a Cyrillic one.
    Latin,
    /// An ASCII punctuation mark, which every script uses, so that it takes no side in the
    /// script of a line or a page.
    Neutral,
}

/// How many kinds there are.
pub(crate) const KINDS: usize = 4;

impl Kind {
    /// The position of the kind in a table with one slot for each.
    pub(crate) fn index(self) -> usize {
        match self {
            Self::Hangul => 0,
            Self::Ideographic | Self::WideMark => 1,
            Self::WideLetter | Self::AsciiLetter | Self::Latin => 2,
            Self::WideDigit | Self::AsciiDigit | Self::Neutral => 3,
        }
    }

    /// Whether the kind stands on the cells of ideographic text.
    pub(crate) fn is_ideographic(self) -> bool {
        matches!(self, Self::Ideographic | Self::WideMark)
    }

    /// Whether a character of the kind is evidence of the script of its line and page.
    pub(crate) fn tells_script(self) -> bool {
        !matches!(self, Self::WideMark) && self.index() != Self::Neutral.index()
    }
}

/// The katakana middle dot, which is a mark of the cells and no evidence of a script.
pub(crate) const CELL_MARK: char = '\u{30FB}';

/// The kind of a character, from its Unicode block.
pub(crate) fn kind_of(c: char) -> Kind {
    match c as u32 {
        0xAC00..=0xD7A3 => Kind::Hangul,
        0xFF10..=0xFF19 => Kind::WideDigit,
        0xFF21..=0xFF3A | 0xFF41..=0xFF5A => Kind::WideLetter,
        0xFF01..=0xFF0F | 0xFF1A..=0xFF20 | 0xFF3B..=0xFF40 | 0xFF5B..=0xFF5E => Kind::WideMark,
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
        0x30..=0x39 => Kind::AsciiDigit,
        0x41..=0x5A | 0x61..=0x7A => Kind::AsciiLetter,
        0x20..=0x40 | 0x5B..=0x60 | 0x7B..=0x7E => Kind::Neutral,
        _ => Kind::Latin,
    }
}

/// The other form of an ASCII letter or digit and of a full-width one, which has the same shape
/// on the grid of an ideographic character or off it, and the ASCII form of a full-width mark.
pub(crate) fn twin_of(c: char) -> Option<char> {
    let shifted = match c {
        '0'..='9' | 'A'..='Z' | 'a'..='z' => c as u32 + 0xFEE0,
        '０'..='９' | 'Ａ'..='Ｚ' | 'ａ'..='ｚ' => c as u32 - 0xFEE0,
        _ if kind_of(c) == Kind::WideMark => c as u32 - 0xFEE0,
        _ => return None,
    };
    char::from_u32(shifted)
}

/// How many characters of each kind a page has shown so far, which tells a cell of a few
/// glyphs what script its page is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tally {
    counts: [u64; KINDS],
}

impl Tally {
    /// Counts the characters of `text`, each as much as `weight`, so that what the reader is
    /// sure of outweighs what it read from noise.
    pub(crate) fn add(&mut self, text: &str, weight: u32) {
        for c in text.chars() {
            let kind = kind_of(c);
            if kind.tells_script() && c != CELL_MARK {
                let slot = &mut self.counts[kind.index()];
                *slot = slot.saturating_add(u64::from(weight));
            }
        }
    }

    /// The shares of the kinds as pseudo counts that add up to about `mass`, or all zero before
    /// the page has shown any character.
    pub(crate) fn prior(&self, mass: u32) -> [u32; KINDS] {
        let total: u64 = self.counts.iter().sum();
        if total == 0 {
            return [0; KINDS];
        }
        self.counts
            .map(|count| ((count * u64::from(mass) + total / 2) / total) as u32)
    }
}

/// Whether the writing systems of a class tell those of its page: a Han character that not
/// every system writes, or a kana.
pub(crate) fn tells_system(systems: u8) -> bool {
    systems != 0 && systems != (1 << SYSTEMS) - 1
}

/// Whether a page sets its full-width marks in the middle of their cells, as a page of
/// traditional Chinese does, from the characters of each kind it has `shown` and the characters
/// of each writing system it has `seen`. Ideographic characters are the kind it has shown most,
/// so that a Han character read from noise on a page of letters decides nothing, and it has seen
/// more characters of traditional Chinese than of simplified Chinese and no fewer than of
/// Japanese, since nearly every traditional character is a Japanese one too and only a kana or
/// a character that Japanese alone writes tells the two apart.
pub(crate) fn sets_marks_in_the_middle(shown: [u32; KINDS], seen: [u32; SYSTEMS]) -> bool {
    let ideographic = Kind::Ideographic.index();
    let leads = shown
        .iter()
        .enumerate()
        .all(|(kind, &count)| kind == ideographic || count < shown[ideographic]);
    let [simplified, traditional, japanese] = seen;
    leads && traditional > simplified && traditional >= japanese
}

/// How many Han characters and kana of each writing system a text shows, counting only those
/// that not every system writes, which tells a look-alike of another system from the character
/// the page means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Systems {
    seen: [u64; SYSTEMS],
}

impl Systems {
    /// Counts a character by the writing systems of its class.
    pub(crate) fn add(&mut self, systems: u8) {
        if tells_system(systems) {
            for (system, seen) in self.seen.iter_mut().enumerate() {
                if systems >> system & 1 == 1 {
                    *seen = seen.saturating_add(1);
                }
            }
        }
    }

    /// Counts the characters of a part of the text, each as much as `weight`, so that what the
    /// reader is sure of outweighs what it read from noise.
    pub(crate) fn take(&mut self, part: Self, weight: u32) {
        for (seen, more) in self.seen.iter_mut().zip(part.seen) {
            *seen = seen.saturating_add(more.saturating_mul(u64::from(weight)));
        }
    }

    /// The characters shown of each writing system as counts of which the largest is at most
    /// `mass`, where `unit` is the weight of one character, so that a long page holds its
    /// writing system no harder than a short one.
    pub(crate) fn prior(&self, unit: u32, mass: u32) -> [u32; SYSTEMS] {
        let most = self.seen.into_iter().max().unwrap_or(0);
        let full = u64::from(unit.max(1)).saturating_mul(u64::from(mass));
        let (scale, unit) = if most > full {
            (u128::from(mass), u128::from(most))
        } else {
            (1, u128::from(unit.max(1)))
        };
        self.seen.map(|seen| {
            u32::try_from((u128::from(seen) * scale + unit / 2) / unit).unwrap_or(u32::MAX)
        })
    }
}

#[cfg(test)]
#[path = "script.test.rs"]
mod tests;
