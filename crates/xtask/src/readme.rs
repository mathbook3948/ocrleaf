use std::error::Error;
use std::fs;
use std::path::Path;

const ROOT_README: &str = "README.md";
const CRATE_README: &str = "crates/ocrleaf/README.md";
const KOREAN_README: &str = "README.ko.md";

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

pub fn check(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let copy = workspace_root.join(CRATE_README);
    let copy_is_symlink = fs::symlink_metadata(&copy)?.file_type().is_symlink();
    let root = fs::read_to_string(workspace_root.join(ROOT_README))?;
    let mut problems = copy_problems(root.as_bytes(), &fs::read(&copy)?, copy_is_symlink);
    let korean = match fs::read_to_string(workspace_root.join(KOREAN_README)) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    problems.extend(translation_problems(&root, korean.as_deref()));
    Ok(problems)
}

#[cfg(test)]
#[path = "readme.test.rs"]
mod tests;
