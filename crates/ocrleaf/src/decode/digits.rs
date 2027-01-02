use crate::decode::Reading;
use crate::decode::Scored;
use crate::decode::kind_at;
use crate::recognizer::InkBox;
use crate::script::Kind;

/// How many digits there are.
pub(crate) const DIGITS: usize = 10;
const WIDTH_WEIGHT: i64 = 50_000;

/// How wide a page draws each digit, in thousandths of its height, from the numbers it has shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DigitWidths {
    sums: [i64; DIGITS],
    counts: [i64; DIGITS],
}

fn width_of(ink: InkBox) -> i64 {
    i64::from(ink.x1 - ink.x0) * 1000 / i64::from(ink.y1 - ink.y0).max(1)
}

impl DigitWidths {
    pub(crate) fn add(&mut self, other: &Self) {
        for digit in 0..DIGITS {
            self.sums[digit] += other.sums[digit];
            self.counts[digit] += other.counts[digit];
        }
    }

    /// Takes one more digit of this value, as wide as `width` thousandths of its height.
    pub(crate) fn show(&mut self, digit: usize, width: i64) {
        self.sums[digit] += width;
        self.counts[digit] += 1;
    }

    fn mean(&self, digit: usize) -> Option<i64> {
        let count = self.counts.get(digit).copied().filter(|&count| count > 0)?;
        Some(self.sums[digit] / count)
    }

    /// Whether the page has shown any digit.
    pub(crate) fn any(&self) -> bool {
        self.counts.iter().any(|&count| count > 0)
    }

    /// The cost of reading `ink` as the digit of this value, which grows with the square of how
    /// much wider it stands than the page draws that digit. A digit the page has not shown costs
    /// nothing, and neither does a narrower one, which may have lost ink.
    pub(crate) fn cost(&self, digit: usize, ink: InkBox) -> i64 {
        self.mean(digit).map_or(0, |mean| {
            let over = (width_of(ink) - mean).max(0);
            WIDTH_WEIGHT * over * over / 1_000_000
        })
    }
}

/// What the digits of a reading say: the widths of those in a number of at least two values that
/// touches no letter and no underscore, which shape and neighbours both speak for, and whether a
/// digit beside a letter or an underscore is one that `known` has no width of. `digits`
/// holds the class of each digit by its value.
pub(crate) fn digit_widths(
    reading: &Reading,
    scored: &[Scored],
    kinds: &[Kind],
    (digits, underscore): (&[u32; DIGITS], u32),
    known: &DigitWidths,
) -> (DigitWidths, bool) {
    let class_at = |at: usize| reading.chars.get(at).map(|&(class, _)| class);
    let is_digit = |at: usize| class_at(at).is_some_and(|c| kind_at(kinds, c) == Kind::AsciiDigit);
    let names = |at: usize| {
        class_at(at).is_some_and(|c| c == underscore || kind_at(kinds, c) == Kind::AsciiLetter)
    };
    let mut shown = DigitWidths::default();
    let mut doubtful = false;
    let mut at = 0;
    while at < reading.chars.len() {
        let from = at;
        while is_digit(at) {
            at += 1;
        }
        if at == from {
            at += 1;
            continue;
        }
        let named = names(at) || from.checked_sub(1).is_some_and(names);
        let varied = (from..at).any(|other| class_at(other) != class_at(from));
        for place in from..at {
            let class = reading.chars[place].0;
            let Some(digit) = digits.iter().position(|&held| held == class) else {
                continue;
            };
            if named {
                doubtful |= known.mean(digit).is_none();
                continue;
            }
            let ink = reading
                .scored_at
                .get(place)
                .and_then(|&index| scored[index as usize].recognition)
                .map(|recognition| recognition.ink);
            if let Some(ink) = ink.filter(|_| varied) {
                shown.show(digit, width_of(ink));
            }
        }
    }
    (shown, doubtful)
}

#[cfg(test)]
#[path = "digits.test.rs"]
mod tests;
