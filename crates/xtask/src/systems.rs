//! Whether a pull request's checks run on macOS and Windows besides Linux.
//!
//! macOS runners are the scarce ones, so a pull request waits for one only when a file it changes
//! can behave differently there. A Rust source cannot when no build condition names a platform,
//! neither inside the file nor on the `mod` line that brings it in, when it calls no function of the
//! system's math library, whose last digit differs between systems, and when it is no build script.
//! Fixtures, data files, docs, and guard rules are checked out byte for byte on every system. Every
//! other file, such as a manifest, a tool version, or the check workflow, counts as able to. The
//! main branch runs every system on every push, so what this lets through is seen there.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;
use std::io::Read;
use std::path::Path;

const PLATFORM_WORDS: [&str; 9] = [
    "target_os",
    "target_family",
    "target_vendor",
    "target_env",
    "target_arch",
    "target_endian",
    "target_pointer_width",
    "windows",
    "unix",
];
const SYSTEM_MATH: [&str; 22] = [
    "sin", "cos", "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "exp",
    "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10", "powf", "cbrt", "hypot",
];
const BUILD_SCRIPT_CONDITION: &str = "CARGO_CFG_";
const DECIDES_THE_SYSTEMS: [&str; 2] =
    [".github/workflows/check.yml", "crates/xtask/src/systems.rs"];
const SAME_ON_EVERY_SYSTEM: [&str; 9] = [
    ".agents/",
    ".github/",
    "crates/",
    "docs/",
    "eval/",
    "guard-tests/",
    "guards/",
    "web/",
    "wrangler.jsonc",
];
const BUILD_FILES: [&str; 3] = ["Cargo.toml", "Cargo.lock", "build.rs"];
const TOO_MANY_TO_LIST: usize = 3000;

#[derive(Debug, Default, PartialEq, Eq)]
struct Platform {
    files: BTreeSet<String>,
    folders: Vec<String>,
}

impl Platform {
    fn of(sources: &BTreeMap<String, String>) -> Self {
        let mut platform = Self::default();
        for (path, text) in sources {
            if names_a_platform(text) || calls_system_math(text) {
                platform.files.insert(path.clone());
            }
            let Some((folder, file)) = path.rsplit_once('/') else {
                continue;
            };
            let stem = file.split('.').next().unwrap_or_default();
            for module in platform_modules(text) {
                if let Some(file) = module.path {
                    platform.files.insert(format!("{folder}/{file}"));
                    continue;
                }
                for home in [folder.to_owned(), format!("{folder}/{stem}")] {
                    platform.files.insert(format!("{home}/{}.rs", module.name));
                    platform.folders.push(format!("{home}/{}/", module.name));
                }
            }
        }
        platform
    }

    fn holds(&self, path: &str) -> bool {
        self.files.contains(path) || self.folders.iter().any(|folder| path.starts_with(folder))
    }
}

fn needs_every_system(changed: &[&str], sources: &BTreeMap<String, String>) -> bool {
    if changed.is_empty() || changed.len() >= TOO_MANY_TO_LIST {
        return true;
    }
    let platform = Platform::of(sources);
    changed.iter().any(|path| {
        let file = path.rsplit('/').next().unwrap_or_default();
        if DECIDES_THE_SYSTEMS.contains(path) || BUILD_FILES.contains(&file) {
            true
        } else if path.ends_with(".rs") {
            !sources.contains_key(*path) || platform.holds(path)
        } else {
            !path.ends_with(".md")
                && !SAME_ON_EVERY_SYSTEM
                    .iter()
                    .any(|folder| path.starts_with(folder))
        }
    })
}

fn names_a_platform(text: &str) -> bool {
    if text.contains(BUILD_SCRIPT_CONDITION) {
        return true;
    }
    let mut rest = text;
    while let Some(at) = rest.find("cfg") {
        rest = &rest[at + "cfg".len()..];
        let condition = rest
            .strip_prefix("_attr")
            .unwrap_or(rest)
            .trim_start_matches('!')
            .trim_start();
        if enclosed(condition, '(', ')').is_some_and(has_platform_word) {
            return true;
        }
    }
    false
}

fn calls_system_math(text: &str) -> bool {
    text.split('(').any(|before| {
        let name = before
            .rsplit(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
            .next()
            .unwrap_or_default();
        let caller = &before[..before.len() - name.len()];
        SYSTEM_MATH.contains(&name)
            && (caller.ends_with('.') || caller.ends_with("f32::") || caller.ends_with("f64::"))
    })
}

fn has_platform_word(condition: &str) -> bool {
    condition
        .split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
        .any(|word| PLATFORM_WORDS.contains(&word))
}

fn enclosed(text: &str, open: char, close: char) -> Option<&str> {
    let inner = text.strip_prefix(open)?;
    let mut depth = 1_usize;
    for (at, letter) in inner.char_indices() {
        if letter == open {
            depth += 1;
        } else if letter == close {
            depth -= 1;
            if depth == 0 {
                return Some(&inner[..at]);
            }
        }
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
struct Module {
    name: String,
    path: Option<String>,
}

fn platform_modules(text: &str) -> Vec<Module> {
    let mut modules = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("#[") {
        rest = &rest[at..];
        let mut on_platform = false;
        let mut path = None;
        while let Some(attribute) = rest
            .trim_start()
            .strip_prefix('#')
            .and_then(|bracket| enclosed(bracket, '[', ']'))
        {
            on_platform |= names_a_platform(attribute);
            if attribute.trim_start().starts_with("path") {
                path = attribute.split('"').nth(1).map(str::to_owned);
            }
            rest = &rest.trim_start()[attribute.len() + "#[]".len()..];
        }
        if rest.starts_with("#[") {
            rest = &rest["#[".len()..];
        } else if on_platform && let Some(name) = declared_module(rest) {
            modules.push(Module { name, path });
        }
    }
    modules
}

fn declared_module(item: &str) -> Option<String> {
    let item = item.trim_start();
    let item = item.strip_prefix("pub").map_or(item, |visible| {
        let scope = enclosed(visible, '(', ')').map_or(0, |scope| scope.len() + "()".len());
        visible[scope..].trim_start()
    });
    let (name, _) = item.strip_prefix("mod ")?.split_once(';')?;
    let name = name.trim();
    name.chars()
        .all(|letter| letter.is_alphanumeric() || letter == '_')
        .then(|| name.to_owned())
}

fn read_sources(
    folder: &Path,
    root: &Path,
    sources: &mut BTreeMap<String, String>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            read_sources(&path, root, sources)?;
        } else if path.extension().is_some_and(|extension| extension == "rs")
            && let Ok(relative) = path.strip_prefix(root)
        {
            let relative = relative.to_string_lossy().replace('\\', "/");
            sources.insert(relative, std::fs::read_to_string(&path)?);
        }
    }
    Ok(())
}

pub fn run(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut listing = String::new();
    std::io::stdin().read_to_string(&mut listing)?;
    let changed: Vec<&str> = listing.lines().filter(|path| !path.is_empty()).collect();
    let mut sources = BTreeMap::new();
    read_sources(&workspace_root.join("crates"), workspace_root, &mut sources)?;
    println!("every={}", needs_every_system(&changed, &sources));
    Ok(Vec::new())
}

#[cfg(test)]
#[path = "systems.test.rs"]
mod tests;
