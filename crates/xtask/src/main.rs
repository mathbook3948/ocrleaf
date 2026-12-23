mod charset;
mod commits;
mod docs;
mod fetch;
mod fonts;
mod forbidden_chars;
mod harvest;
mod held_out;
mod hooks;
mod layout;
mod lda;
mod lm;
mod lm_counts;
mod lm_datasets;
mod lm_sources;
mod lm_variants;
mod page_specs;
mod pages;
mod pairs;
mod reaches;
mod readme;
mod render;
mod systems;
mod tasks;
mod template_fonts;
mod templates;
mod tune;

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut args = std::env::args().skip(1);
    let guard = args.next().unwrap_or_default();
    let argument = args.next();

    let violations = match guard.as_str() {
        "commit-msg" => commits::check_message(&workspace_root, argument.as_deref()),
        "commits" => commits::check_range(&workspace_root, argument.as_deref()),
        "forbidden-chars" => forbidden_chars::run(&workspace_root),
        "docs" => docs::check(&workspace_root),
        "docs-write" => docs::write(&workspace_root),
        "hooks" => hooks::check(&workspace_root),
        "lm" => lm::write(&workspace_root),
        "pages" => pages::write(&workspace_root),
        "pairs" => pairs::write(&workspace_root),
        "readme" => readme::check(&workspace_root),
        "styles" => templates::write_styles(&workspace_root),
        "systems" => systems::run(&workspace_root),
        "tasks" => tasks::check(&workspace_root),
        "templates" => templates::write(&workspace_root),
        "tune" => tune::write(&workspace_root),
        _ => {
            eprintln!(
                "usage: xtask <commit-msg|commits|forbidden-chars|docs|docs-write|hooks|lm|pages|pairs|readme|styles|systems|tasks|templates|tune>"
            );
            return ExitCode::from(2);
        }
    };

    match violations {
        Ok(violations) if violations.is_empty() => ExitCode::SUCCESS,
        Ok(violations) => {
            for violation in violations {
                eprintln!("{guard}: {violation}");
            }
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{guard}: {error}");
            ExitCode::FAILURE
        }
    }
}
