use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;

use crate::fetch;

const CACHE: &str = ".cache/charsets";
const ICU_ROOT: &str =
    "https://raw.githubusercontent.com/unicode-org/icu/release-76-1/icu4c/source/data/mappings";

pub struct Source {
    pub file: &'static str,
    pub sha256: &'static str,
}

pub const GB2312: Source = Source {
    file: "ibm-1383_P110-1999.ucm",
    sha256: "d79f8d1395a819811e34a9fb4aa151f96a861de002484b542c2feecb226c11a3",
};
pub const BIG5: Source = Source {
    file: "windows-950-2000.ucm",
    sha256: "6611b22712f101597c790b6bcd6aa1b9e3220e0e3707a7a0485d236d89e03e7e",
};
pub const JIS_X_0208: Source = Source {
    file: "ibm-954_P101-2007.ucm",
    sha256: "8549cfb10c3ba0add32c781cbfad69db20625102961df3b7dea15369aa76931f",
};

const HANGUL_SYLLABLES: (u32, u32) = (0xAC00, 0xD7A3);

const EXTRA_RANGES: &[(u32, u32)] = &[
    (0x21, 0x7E),
    (0xA1, 0xA3),
    (0xA5, 0xA5),
    (0xA7, 0xA7),
    (0xA9, 0xA9),
    (0xAB, 0xAB),
    (0xAE, 0xAE),
    (0xB0, 0xB1),
    (0xB7, 0xB7),
    (0xBB, 0xBF),
    (0xC0, 0xD6),
    (0xD8, 0xF6),
    (0xF8, 0xFF),
    (0x2010, 0x2015),
    (0x2018, 0x201F),
    (0x2020, 0x2022),
    (0x2025, 0x2026),
    (0x2030, 0x2033),
    (0x203B, 0x203B),
    (0x20A9, 0x20A9),
    (0x20AC, 0x20AC),
    (0x2103, 0x2103),
    (0x2190, 0x2195),
    (0x21D2, 0x21D2),
    (0x21D4, 0x21D4),
    (0x2212, 0x2212),
    (0x221E, 0x221E),
    (0x2260, 0x2260),
    (0x2264, 0x2265),
    (0x2460, 0x2473),
    (0x25A0, 0x25A1),
    (0x25B2, 0x25B3),
    (0x25BC, 0x25BD),
    (0x25C6, 0x25C7),
    (0x25CB, 0x25CB),
    (0x25CE, 0x25CF),
    (0x2605, 0x2606),
    (0x3001, 0x3003),
    (0x3005, 0x3007),
    (0x3008, 0x3011),
    (0x3014, 0x3015),
    (0x301C, 0x301C),
    (0x3041, 0x3096),
    (0x309B, 0x309E),
    (0x30A1, 0x30FA),
    (0x30FB, 0x30FE),
    (0x3131, 0x3163),
    (0x318D, 0x318D),
    (0xFF01, 0xFF5E),
    (0xFFE0, 0xFFE5),
];

#[derive(Debug, PartialEq, Eq)]
pub struct Mapping {
    pub code_point: u32,
    pub bytes: Vec<u8>,
    pub precision: u8,
}

pub fn parse_ucm(text: &str) -> Vec<Mapping> {
    let mut mappings = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("<U") else {
            continue;
        };
        let Some((code, rest)) = rest.split_once('>') else {
            continue;
        };
        let mut fields = rest.split_whitespace();
        let (Some(bytes), Some(flag)) = (fields.next(), fields.next()) else {
            continue;
        };
        let Some(precision) = flag.strip_prefix('|').and_then(|p| p.parse::<u8>().ok()) else {
            continue;
        };
        let Ok(code_point) = u32::from_str_radix(code, 16) else {
            continue;
        };
        let decoded: Option<Vec<u8>> = bytes
            .split("\\x")
            .skip(1)
            .map(|hex| u8::from_str_radix(hex, 16).ok())
            .collect();
        if let Some(bytes) = decoded {
            mappings.push(Mapping {
                code_point,
                bytes,
                precision,
            });
        }
    }
    mappings
}

pub fn is_hanzi(code_point: u32) -> bool {
    matches!(code_point, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

fn decodable(mapping: &Mapping) -> bool {
    mapping.precision == 0 || mapping.precision == 3
}

pub fn gb2312_hanzi(mappings: &[Mapping]) -> BTreeSet<u32> {
    mappings
        .iter()
        .filter(|m| decodable(m) && is_hanzi(m.code_point))
        .filter(|m| matches!(m.bytes[..], [0xB0..=0xF7, 0xA1..=0xFE]))
        .map(|m| m.code_point)
        .collect()
}

pub fn big5_hanzi(mappings: &[Mapping]) -> BTreeSet<u32> {
    let in_range = |lead: u8, trail: u8| {
        let trail_ok = matches!(trail, 0x40..=0x7E | 0xA1..=0xFE);
        trail_ok
            && match lead {
                0xA4..=0xC5 | 0xC9..=0xF8 => true,
                0xC6 => trail <= 0x7E,
                0xF9 => trail <= 0xD5,
                _ => false,
            }
    };
    mappings
        .iter()
        .filter(|m| decodable(m) && is_hanzi(m.code_point))
        .filter(|m| matches!(m.bytes[..], [lead, trail] if in_range(lead, trail)))
        .map(|m| m.code_point)
        .collect()
}

pub fn jis_kanji(mappings: &[Mapping]) -> BTreeSet<u32> {
    mappings
        .iter()
        .filter(|m| decodable(m) && is_hanzi(m.code_point))
        .filter(|m| matches!(m.bytes[..], [0xB0..=0xF4, 0xA1..=0xFE]))
        .map(|m| m.code_point)
        .collect()
}

pub fn extras() -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    set.extend(HANGUL_SYLLABLES.0..=HANGUL_SYLLABLES.1);
    for &(from, to) in EXTRA_RANGES {
        set.extend(from..=to);
    }
    set
}

pub struct Charset {
    pub chars: Vec<char>,
    pub hangul: usize,
    pub hanzi: usize,
}

pub fn merge(
    gb: &BTreeSet<u32>,
    big5: &BTreeSet<u32>,
    jis: &BTreeSet<u32>,
    extra: &BTreeSet<u32>,
) -> Charset {
    let hanzi: BTreeSet<u32> = gb.iter().chain(big5).chain(jis).copied().collect();
    let all: BTreeSet<u32> = hanzi.iter().chain(extra).copied().collect();
    Charset {
        chars: all.iter().filter_map(|&c| char::from_u32(c)).collect(),
        hangul: extra
            .iter()
            .filter(|&&c| (HANGUL_SYLLABLES.0..=HANGUL_SYLLABLES.1).contains(&c))
            .count(),
        hanzi: hanzi.len(),
    }
}

fn load(workspace_root: &Path, source: &Source) -> Result<Vec<Mapping>, Box<dyn Error>> {
    let bytes = fetch::cached(
        &workspace_root.join(CACHE),
        source.file,
        &format!("{ICU_ROOT}/{}", source.file),
        source.sha256,
    )?;
    Ok(parse_ucm(&String::from_utf8(bytes)?))
}

/// The bit of a Han character of simplified Chinese in the writing systems of a class.
pub const SIMPLIFIED: u8 = 1;
/// The bit of a Han character of traditional Chinese.
pub const TRADITIONAL: u8 = 2;
/// The bit of a Han character of Japanese.
pub const JAPANESE: u8 = 4;

const KANA: [(u32, u32); 3] = [(0x3041, 0x309F), (0x30A1, 0x30FA), (0x30FC, 0x30FF)];
const LATIN_MIDDLE_DOT: u32 = 0xB7;

pub fn systems_of(
    chars: &[char],
    gb: &BTreeSet<u32>,
    big5: &BTreeSet<u32>,
    jis: &BTreeSet<u32>,
) -> Vec<u8> {
    chars
        .iter()
        .map(|&c| {
            let code = c as u32;
            if KANA
                .iter()
                .any(|&(first, last)| (first..=last).contains(&code))
            {
                return JAPANESE;
            }
            if code == LATIN_MIDDLE_DOT {
                return SIMPLIFIED | TRADITIONAL;
            }
            let bit = |set: &BTreeSet<u32>, bit: u8| if set.contains(&code) { bit } else { 0 };
            bit(gb, SIMPLIFIED) | bit(big5, TRADITIONAL) | bit(jis, JAPANESE)
        })
        .collect()
}

pub fn systems(workspace_root: &Path, chars: &[char]) -> Result<Vec<u8>, Box<dyn Error>> {
    let gb = gb2312_hanzi(&load(workspace_root, &GB2312)?);
    let big5 = big5_hanzi(&load(workspace_root, &BIG5)?);
    let jis = jis_kanji(&load(workspace_root, &JIS_X_0208)?);
    Ok(systems_of(chars, &gb, &big5, &jis))
}

pub fn build(workspace_root: &Path) -> Result<Charset, Box<dyn Error>> {
    let gb = gb2312_hanzi(&load(workspace_root, &GB2312)?);
    let big5 = big5_hanzi(&load(workspace_root, &BIG5)?);
    let jis = jis_kanji(&load(workspace_root, &JIS_X_0208)?);
    Ok(merge(&gb, &big5, &jis, &extras()))
}

#[cfg(test)]
#[path = "charset.test.rs"]
mod tests;
