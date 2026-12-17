use std::error::Error;
use std::fs;
use std::path::Path;

const ROOT_README: &str = "README.md";
const CRATE_README: &str = "crates/ocrleaf/README.md";
const KOREAN_README: &str = "README.ko.md";
const EXAMPLES: [(&str, u32); 3] = [
    (".github/assets/korean.png", 300),
    (".github/assets/table.png", 300),
    (".github/assets/scan.png", 200),
];

pub fn copy_problems(root: &[u8], copy: &[u8], copy_is_symlink: bool) -> Vec<String> {
    if copy_is_symlink {
        return vec![format!(
            "{CRATE_README} is a symlink, which a checkout without symlinks turns into a text file, so make it a copy of {ROOT_README}"
        )];
    }
    if root != copy {
        return vec![format!(
            "{CRATE_README} differs from {ROOT_README}, copy {ROOT_README} over it"
        )];
    }
    Vec::new()
}

pub fn link_problems(root: &str) -> Vec<String> {
    root.split("](")
        .skip(1)
        .filter_map(|rest| rest.split_once(')').map(|(target, _)| target))
        .filter(|target| !target.starts_with("https://") && !target.starts_with('#'))
        .map(|target| {
            format!(
                "{ROOT_README} links to `{target}`, which breaks in the crates.io copy, so link with an absolute https URL"
            )
        })
        .collect()
}

pub fn translation_problems(root: &str, korean: Option<&str>) -> Vec<String> {
    let Some(korean) = korean else {
        return vec![format!(
            "{KOREAN_README} is missing, write the Korean README next to {ROOT_README}"
        )];
    };
    let mut problems = Vec::new();
    if !root.contains(&format!("{KOREAN_README})")) {
        problems.push(format!("{ROOT_README} does not link to {KOREAN_README}"));
    }
    if !korean.contains(&format!("{ROOT_README})")) {
        problems.push(format!("{KOREAN_README} does not link to {ROOT_README}"));
    }
    problems
}

/// A README must hold, in a text block, the text that ocrleaf reads from each
/// example image now, so no example is edited by hand or goes stale.
pub fn example_problems(readme_name: &str, readme: &str, image: &str, text: &str) -> Vec<String> {
    let block = format!("```text\n{}\n```", text.trim_end());
    if readme.contains(&block) {
        return Vec::new();
    }
    vec![format!(
        "{readme_name} does not hold the current text of {image}, run python3 .github/assets/showcase.py and paste what it prints into the example block"
    )]
}

fn example_text(workspace_root: &Path, path: &str, dpi: u32) -> Result<String, Box<dyn Error>> {
    let image = corpus::read_png(&workspace_root.join(path))?;
    let text = ocrleaf::read_gray(
        image.width,
        image.height,
        Some(dpi),
        &image.pixels,
        &ocrleaf::Options::default(),
    )?;
    Ok(text.to_plain_string())
}

pub fn check(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let copy = workspace_root.join(CRATE_README);
    let copy_is_symlink = fs::symlink_metadata(&copy)?.file_type().is_symlink();
    let root = fs::read_to_string(workspace_root.join(ROOT_README))?;
    let mut problems = copy_problems(root.as_bytes(), &fs::read(&copy)?, copy_is_symlink);
    problems.extend(link_problems(&root));
    let korean = match fs::read_to_string(workspace_root.join(KOREAN_README)) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    problems.extend(translation_problems(&root, korean.as_deref()));
    for (image, dpi) in EXAMPLES {
        let text = example_text(workspace_root, image, dpi)?;
        problems.extend(example_problems(ROOT_README, &root, image, &text));
        if let Some(korean) = &korean {
            problems.extend(example_problems(KOREAN_README, korean, image, &text));
        }
    }
    Ok(problems)
}

#[cfg(test)]
#[path = "readme.test.rs"]
mod tests;
