use ab_glyph::Font;
use ab_glyph::FontVec;

const SIDES: usize = 2;

/// The side bearings of a character in a font, in ems: the room its advance leaves on the left
/// of its ink and then on the right. A bearing is negative where the ink reaches past the
/// advance, as the hook of an f does in many fonts.
pub fn bearings(font: &FontVec, c: char) -> Option<[f64; SIDES]> {
    let id = font.glyph_id(c);
    if id.0 == 0 {
        return None;
    }
    let units = f64::from(font.units_per_em()?);
    let bounds = font.outline(id)?.bounds;
    let advance = f64::from(font.h_advance_unscaled(id));
    Some([
        f64::from(bounds.min.x) / units,
        (advance - f64::from(bounds.max.x)) / units,
    ])
}

fn mean(found: &[[f64; SIDES]], side: usize) -> f64 {
    found.iter().map(|bearing| bearing[side]).sum::<f64>() / found.len().max(1) as f64
}

fn deviation(found: &[[f64; SIDES]], side: usize) -> f64 {
    let center = mean(found, side);
    let spread = found
        .iter()
        .map(|bearing| (bearing[side] - center).powi(2))
        .sum::<f64>()
        / found.len().max(1) as f64;
    spread.sqrt()
}

/// The reach of every class on its left and on its right, in thousandths of an em, from the
/// bearings of the class in every font that draws it. The typical bearing is the mean over the
/// lowercase ASCII letters, since the word gap of a line is learned from the gaps between its
/// letters, which are mostly those. A class reaches by what its mean bearing falls short of the
/// typical one, with one deviation of its bearing across the fonts added, since the font of a
/// page is not known. A class that no font draws, or whose bearing is never that small, has no
/// reach.
pub fn reaches(chars: &[char], found: &[Vec<[f64; SIDES]>]) -> Vec<[u8; SIDES]> {
    let typical: [f64; SIDES] = std::array::from_fn(|side| {
        let letters: Vec<f64> = chars
            .iter()
            .zip(found)
            .filter(|(c, bearings)| c.is_ascii_lowercase() && !bearings.is_empty())
            .map(|(_, bearings)| mean(bearings, side))
            .collect();
        letters.iter().sum::<f64>() / letters.len().max(1) as f64
    });
    found
        .iter()
        .map(|bearings| {
            std::array::from_fn(|side| {
                if bearings.is_empty() {
                    return 0;
                }
                let short = typical[side] - mean(bearings, side) + deviation(bearings, side);
                (short * 1000.0).round().clamp(0.0, 255.0) as u8
            })
        })
        .collect()
}

/// The mean side bearings of every class over the fonts that draw it, in thousandths of an em.
/// A class that no font draws has none.
pub fn means(found: &[Vec<[f64; SIDES]>]) -> Vec<[i16; SIDES]> {
    found
        .iter()
        .map(|bearings| {
            std::array::from_fn(|side| {
                if bearings.is_empty() {
                    return 0;
                }
                (mean(bearings, side) * 1000.0)
                    .round()
                    .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "reaches.test.rs"]
mod tests;
