# Check tiers

Decides which checks run on a commit, a push, and a pull request.

## Background

Every change is reviewed against the same rules, so the rules live in tools that run the same way on a laptop and in CI.

## Decisions

- Every pull request runs `mise run check`, and merges only when it passes.
- A pull request runs on macOS and Windows only when a file it changes can behave differently there, since those runners are scarce, and every push to `main` runs all three systems and the web demo build and keeps an issue open while one fails.
- On Linux the tests that read whole pages through the public API run beside the rest of the check as a second job, while macOS and Windows run both in one job.
- A run that GitHub cancelled for want of a free runner alone is started again, up to six attempts.
- The Git hooks run the same `mise` tasks as CI, so a push that passes locally passes the same checks there.
- Every pull request also checks each of its commit subjects, that the crate packages and builds from its packaged files alone, and that it builds on the stable toolchain, which may fail without failing the workflow.
- Every pull request and push to `main` also builds the WebAssembly bindings and the web demo in a `web` job on Linux, reading the `wasm-bindgen` version from `crates/ocrleaf-wasm/Cargo.toml` and checking the downloaded archive against a pinned SHA-256.
- Every push to `main` checks the subject of each commit it adds, which is the pull request title, since pull requests merge by squash.
- Every `mise` task that checks the code runs from a workflow, and a task run only by hand is listed as such in the xtask crate, which a check enforces.
- Code has no comments, and doc comments document only items with a visibility modifier, which ast-grep rules in `guards/` check.
- Unit tests live in a sibling `<name>.test.rs` file.
- Every workflow pins each action to a full commit SHA, and no checkout keeps the token.

## Open

None
