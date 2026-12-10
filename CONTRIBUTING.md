# Contributing to MusicFast

Thanks for helping. MusicFast is a small, offline desktop music player for local files on Linux (X11 and Wayland) and Windows (x64), written in Rust with [gpui](https://github.com/zed-industries/gpui). Please read the product boundaries first: they decide what gets merged.

## Product boundaries

- **Offline.** No network code, no telemetry, no analytics, no update checks, no streaming or online metadata lookups. A pull request that adds an HTTP, TLS, analytics or crash-reporting crate will be closed. `cargo deny check` (the `[bans]` list in `deny.toml`) and the review look for this.
- **Your files stay yours.** Music files are never modified or deleted. The app only reads them, and writes its own small JSON state in its data folder.
- **Linux and Windows.** macOS is not supported.
- **Small and fast.** Say what a new dependency costs in binary size and start time, and ask before you add one. Prefer the standard library and crates already in `Cargo.lock`.
- **Our own design.** Don't copy another product's name, strings, icons or artwork.

If you are unsure whether an idea fits, open a feature request first.

## Build, run and test

Rust 1.95 or newer (see `rust-version` in `Cargo.toml`). On Debian or Ubuntu you need `build-essential pkg-config libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libasound2-dev`. On Windows you need the MSVC build tools with a Windows SDK.

```
cargo build --release --locked
MP_DATA_DIR=/abs/scratch/data ./target/release/musicfast
```

**Tip:** use `MP_DATA_DIR=/abs/scratch/dir` (an absolute path) for development runs, so your own library and playlists are untouched.

The unit tests need neither a display nor an audio device.

## Checks before you open a pull request

CI runs the same commands:

```
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo deny check
```

`cargo deny` needs [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (`cargo install cargo-deny --locked`). Add a test for behaviour that can regress. Windows-only code is checked by the Windows CI job.

## Test media and screenshots

Use **generated, CC0/public-domain, or CC BY (with credit in the README) audio and screenshots only**: in issues, pull requests, README images and test fixtures. Never attach files, screenshots or logs that show private music names, folder paths or your user name. Crop or redact first. Do not commit large media.

## Commits and pull requests

- Small commits with [Conventional Commits](https://www.conventionalcommits.org/) messages: `feat(player): ...`, `fix(playlist): ...`, `docs: ...`, `ci: ...`, `test(store): ...`, `refactor(...)`, `chore(...)`.
- One concern per pull request. Fill in the pull request template, and list the commands and systems you really tested. Write "not verified" for what you could not test.
- Update `CHANGELOG.md` (the `[Unreleased]` section) and the README for user-visible changes.
- Be ready to explain every line you submit, including AI-assisted code.
- By contributing you agree that your work is licensed under the MIT licence (see `LICENSE`). New dependencies must fit the licence list in `deny.toml` and be added to `THIRD-PARTY-NOTICES.md`.

## Releases (maintainer)

Push a tag `vX.Y.Z` that matches the version in `Cargo.toml`. The release workflow builds the Linux tarball and `.deb`, the Windows x86_64 `.zip` (unsigned), `SHA256SUMS` and build-provenance attestations, and uploads them to a **draft** GitHub release. Review the draft and publish it by hand. Publish only CI-built files, never local builds.

Pinned action SHAs are bumped by hand before each release (no Dependabot).

Before tagging, build the Windows exe on a Windows machine the way the workflow does and run it by hand: start it from Explorer (no console window), play a file, and run `--version` in a terminal (the exe has no console: `.\musicfast.exe --version | Out-String` in PowerShell, `musicfast.exe --version | more` in cmd). CI cannot start a GUI.

## Conduct and security

Be kind: see `CODE_OF_CONDUCT.md`. Report vulnerabilities privately as described in `SECURITY.md`.
