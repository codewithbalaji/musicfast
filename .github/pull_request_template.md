## Why

What problem does this solve, and why does it belong in MusicFast (offline, small, fast)?

## What changed

Describe the change. Link the issue, if there is one.

## Verification

List the commands and systems you actually tested (distribution, X11 or Wayland, Windows). Write "not verified" for what you could not test. For UI changes add before and after screenshots with generated, CC0/public-domain or CC BY (credited) music only.

- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --locked --all-targets -- -D warnings`
- [ ] `cargo test --locked` (or the specific tests for the code I changed)
- [ ] `cargo deny check` passes, and I added no network, telemetry or analytics crate
- [ ] Screenshots and test fixtures use generated, CC0/public-domain or CC BY (credited) audio only (no private file names or paths)
- [ ] I added or updated tests for behaviour that can regress
- [ ] I updated the README and `CHANGELOG.md` (`[Unreleased]`) for user-visible changes
- [ ] This pull request is one concern, and I understand every line, including AI-assisted code
