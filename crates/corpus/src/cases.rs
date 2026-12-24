use std::path::Path;
use std::path::PathBuf;

use crate::degrade::Degradation;
use crate::degrade::Page;
use crate::image::GrayImage;
use crate::png_file::ImageError;
use crate::png_file::read_png;
use crate::truth::Truth;

/// The clean pages under `eval/pages`, which `cargo run -p xtask -- pages` generates.
pub const PAGES: [&str; 28] = [
    "en-report",
    "ja-notice",
    "ko-minutes",
    "ko-mixed",
    "ko-small",
    "ko-tables",
    "ko-two-columns",
    "zh-hans-notice",
    "zh-hant-terms",
    "en-dense",
    "ja-plan",
    "ko-report",
    "zh-hans-forum",
    "ko-letter",
    "ko-terms",
    "zh-hant-notice",
    "ja-schedule",
    "en-memo",
    "ko-invoice",
    "ja-timetable",
    "zh-hant-guide",
    "ko-en-form",
    "en-two-columns",
    "en-fine-print",
    "zh-hans-roster",
    "ko-official",
    "ja-guide",
    "ja-novel",
];

/// The pages of held-out round 3 that nobody looked at before the measurement, which no constant,
/// weight, or fix was chosen by looking at. Every other page is a tuning page, including the
/// pages of rounds 1 and 2 and `ja-timetable` and `en-fine-print` of round 3, which were looked
/// at to diagnose a fix. Two Japanese pages joined later, and no reading of them by a change
/// under test was looked at. `ja-novel` is the opening of a public domain novel in a font that
/// no template was fitted on, chosen before any change was measured on it, though after a first
/// font that the engine of that day binarized short of the floor for clean pages, so the
/// held-out pages are pages that engine already passed. `ja-guide` is text written for the page
/// after a change of the Japanese model had been measured elsewhere, so it judges only changes
/// made after it joined.
pub const HELD_OUT: [&str; 6] = [
    "zh-hant-guide",
    "ko-en-form",
    "en-two-columns",
    "zh-hans-roster",
    "ja-guide",
    "ja-novel",
];

/// A named sequence of degradations applied to a clean page.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub name: &'static str,
    pub steps: &'static [Degradation],
}

const SCAN: [Degradation; 3] = [
    Degradation::Rotate { degrees: 0.5 },
    Degradation::Blur { radius: 1 },
    Degradation::Noise { amplitude: 12 },
];

const SCAN_200: [Degradation; 4] = [
    Degradation::Rotate { degrees: 0.5 },
    Degradation::Blur { radius: 1 },
    Degradation::Noise { amplitude: 12 },
    Degradation::Downscale { dpi: 200 },
];

const SCAN_150: [Degradation; 4] = [
    Degradation::Rotate { degrees: 0.5 },
    Degradation::Blur { radius: 1 },
    Degradation::Noise { amplitude: 12 },
    Degradation::Downscale { dpi: 150 },
];

const SCAN_100: [Degradation; 4] = [
    Degradation::Rotate { degrees: 0.5 },
    Degradation::Blur { radius: 1 },
    Degradation::Noise { amplitude: 12 },
    Degradation::Downscale { dpi: 100 },
];

const PHOTO: [Degradation; 5] = [
    Degradation::Lighting { strength: 150 },
    Degradation::Contrast {
        percent: 80,
        shift: -10,
    },
    Degradation::Blur { radius: 2 },
    Degradation::Noise { amplitude: 24 },
    Degradation::Rotate { degrees: 1.0 },
];

/// The degradation sets every page is scored under.
pub const PROFILES: [Profile; 11] = [
    Profile {
        name: "clean",
        steps: &[],
    },
    Profile {
        name: "scan",
        steps: &SCAN,
    },
    Profile {
        name: "rot2",
        steps: &[Degradation::Rotate { degrees: 2.0 }],
    },
    Profile {
        name: "rot5",
        steps: &[Degradation::Rotate { degrees: 5.0 }],
    },
    Profile {
        name: "rot15",
        steps: &[Degradation::Rotate { degrees: 15.0 }],
    },
    Profile {
        name: "rot90",
        steps: &[Degradation::Rotate { degrees: 90.0 }],
    },
    Profile {
        name: "scan200",
        steps: &SCAN_200,
    },
    Profile {
        name: "scan150",
        steps: &SCAN_150,
    },
    Profile {
        name: "scan100",
        steps: &SCAN_100,
    },
    Profile {
        name: "photo",
        steps: &PHOTO,
    },
    Profile {
        name: "scan-dark",
        steps: &[
            Degradation::Contrast {
                percent: 70,
                shift: -25,
            },
            Degradation::Blur { radius: 1 },
            Degradation::Noise { amplitude: 16 },
        ],
    },
];

/// One clean page under one profile.
#[derive(Clone, Copy, Debug)]
pub struct EvalCase {
    pub page: &'static str,
    pub profile: &'static Profile,
}

/// Every page under every profile.
pub fn cases() -> Vec<EvalCase> {
    PAGES
        .iter()
        .flat_map(|&page| {
            PROFILES
                .iter()
                .map(move |profile| EvalCase { page, profile })
        })
        .collect()
}

/// The case of a page under the profile of a name, which must both exist.
pub fn find_case(page: &str, profile: &str) -> EvalCase {
    cases()
        .into_iter()
        .find(|case| case.page == page && case.profile.name == profile)
        .unwrap()
}

/// The pages that are not held out.
pub fn tuning_pages() -> Vec<&'static str> {
    PAGES
        .iter()
        .copied()
        .filter(|page| !HELD_OUT.contains(page))
        .collect()
}

/// The resolution a case leaves its page at, which is 300 dpi unless its profile scales it down.
pub fn dpi_of(case: &EvalCase) -> u32 {
    case.profile
        .steps
        .iter()
        .find_map(|step| match step {
            Degradation::Downscale { dpi } => Some(*dpi),
            _ => None,
        })
        .unwrap_or(300)
}

/// The degraded image of a committed case and the text of its truth.
pub fn image_of(case: &EvalCase) -> (GrayImage, String) {
    let clean = case.load_clean(&pages_dir()).unwrap();
    let page = case.build(&clean);
    (page.image, page.truth.text())
}

/// The folder of the committed clean pages.
pub fn pages_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../eval/pages")
}

impl EvalCase {
    /// Whether the page is held out, so that no constant was chosen by looking at it.
    pub fn is_held_out(&self) -> bool {
        HELD_OUT.contains(&self.page)
    }

    /// The case name, such as `ko-tables/rot5`.
    pub fn name(&self) -> String {
        format!("{}/{}", self.page, self.profile.name)
    }

    /// The clockwise angle the profile turns the page by, in degrees within -90 to 90.
    pub fn skew_degrees(&self) -> f32 {
        let total: f32 = self
            .profile
            .steps
            .iter()
            .map(|step| match step {
                Degradation::Rotate { degrees } => *degrees,
                _ => 0.0,
            })
            .sum();
        (total + 90.0).rem_euclid(180.0) - 90.0
    }

    /// Loads the clean page from the folder, with its image and truth.
    pub fn load_clean(&self, dir: &Path) -> Result<Page, ImageError> {
        let image = read_png(&dir.join(format!("{}.png", self.page)))?;
        let path = dir.join(format!("{}.tsv", self.page));
        let tsv = std::fs::read_to_string(&path)
            .map_err(|error| ImageError::message(format!("{}: {error}", path.display())))?;
        let mut truth = Truth::parse(&tsv)
            .map_err(|error| ImageError::message(format!("{}: {error}", path.display())))?;
        let chars_path = dir.join(format!("{}.chars.tsv", self.page));
        let chars = std::fs::read_to_string(&chars_path)
            .map_err(|error| ImageError::message(format!("{}: {error}", chars_path.display())))?;
        truth
            .parse_chars(&chars)
            .map_err(|error| ImageError::message(format!("{}: {error}", chars_path.display())))?;
        Ok(Page { image, truth })
    }

    /// Degrades a clean page the way this case says. The same case always gives the same page.
    pub fn build(&self, clean: &Page) -> Page {
        let mut seed = fnv1a(self.name().as_bytes());
        let mut page = clean.clone();
        for step in self.profile.steps {
            page = step.apply(&page, seed);
            seed = seed.wrapping_add(1);
        }
        page
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

#[cfg(test)]
#[path = "cases.test.rs"]
mod tests;
