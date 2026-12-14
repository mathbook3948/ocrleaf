# Check tiers

Decides which checks run on a commit, a push, and a pull request.

## Background

Every change is reviewed against the same rules, so the rules live in tools that run the same way on a laptop and in CI.

## Decisions

- Every pull request runs `mise run check` on Linux, macOS, and Windows, and merges only when it passes.
- `mise run check` runs the formatting, guard, license, and lint checks, the rustdoc build, and every test.
- The `pre-commit` hook runs `mise run check-fast`, the `commit-msg` hook checks the commit subject, and the `pre-push` hook runs `mise run check`.
- Every pull request also checks each of its commit subjects, that the crate packages and builds from its packaged files alone, and that it builds on the stable toolchain, which may fail without failing the workflow.
- Every push to `main` checks the subject of each commit it adds, which is the pull request title, since pull requests merge by squash.
- Every `mise` task that checks the code runs from a workflow, and a task run only by hand is listed as such in the xtask crate, which a check enforces.
- Code has no comments, and doc comments document only items with a visibility modifier, which ast-grep rules in `guards/` check.
- Unit tests live in a sibling `<name>.test.rs` file.
- Every workflow pins each action to a full commit SHA, and no checkout keeps the token.

## Open

None
