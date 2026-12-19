/// The scripts that the glyph floors are kept for, in the order of the floors of a profile.
pub const FLOOR_SCRIPTS: [&str; 5] = ["hangul", "hanzi", "kana", "latin", "punct"];

/// The lowest share, in percent, of the glyphs of the tuning pages of a profile whose true
/// character the recognizer ranks first with the line context, for each script in the order of
/// `FLOOR_SCRIPTS`. The template weights must keep every one of them.
pub const GLYPH_FLOORS: [(&str, [f64; 5]); 4] = [
    ("clean", [95.0, 97.5, 89.5, 97.5, 70.5]),
    ("scan", [95.0, 97.0, 89.5, 95.0, 77.0]),
    ("scan150", [92.5, 95.5, 88.5, 91.0, 75.5]),
    ("rot2", [95.5, 97.5, 89.5, 96.0, 72.5]),
];

/// The script that a true character is counted under.
pub fn script_of(c: char) -> &'static str {
    match c as u32 {
        0xAC00..=0xD7A3 => FLOOR_SCRIPTS[0],
        0x3400..=0x9FFF | 0xF900..=0xFAFF => FLOOR_SCRIPTS[1],
        0x3040..=0x30FF => FLOOR_SCRIPTS[2],
        _ if c.is_ascii_alphanumeric() => FLOOR_SCRIPTS[3],
        _ => FLOOR_SCRIPTS[4],
    }
}

/// The floors of `profile` that the given counts miss, each as the script, the share found and
/// the floor, where `counts` gives for each script of `FLOOR_SCRIPTS` the glyphs ranked right with the
/// line context and all glyphs. A profile without floors misses none.
pub fn missed_floors(profile: &str, counts: &[(usize, usize); 5]) -> Vec<(&'static str, f64, f64)> {
    let Some((_, floors)) = GLYPH_FLOORS.iter().find(|(name, _)| *name == profile) else {
        return Vec::new();
    };
    FLOOR_SCRIPTS
        .iter()
        .zip(floors)
        .zip(counts)
        .filter_map(|((&script, &floor), &(right, total))| {
            let share = if total == 0 {
                100.0
            } else {
                100.0 * right as f64 / total as f64
            };
            (share < floor).then_some((script, share, floor))
        })
        .collect()
}

#[cfg(test)]
#[path = "floors.test.rs"]
mod tests;
