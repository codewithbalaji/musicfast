<p align="center">
  <img src="assets/brand/musicfast-256.png" alt="MusicFast logo" width="128">
</p>

<h1 align="center">MusicFast</h1>

<p align="center"><strong>Small, offline music player for Linux and Windows</strong><br>Play your local files. No cloud, no network, no telemetry.</p>

<p align="center">
  <a href="https://github.com/codewithbalaji/musicfast/releases"><strong>Download</strong></a> ·
  <a href="#install">Install</a> ·
  <a href="#usage">Usage</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center">
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Built_with-Rust-e8590c" alt="Built with Rust"></a>
  <a href="#known-limits"><img src="https://img.shields.io/badge/Linux_%C2%B7_Windows-24292f" alt="Linux and Windows"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-e8590c" alt="MIT license"></a>
</p>

![MusicFast playing a track, with the track list on the right](docs/screenshot.png)

## What it does

MusicFast is a small desktop player for the music files already on your computer (MP3, FLAC, Ogg Vorbis, WAV, MP4/M4A). Add folders, pick a track, and play. It has playlists, shuffle and repeat, cover art and tags, and it remembers where you stopped. It never touches the network and never modifies your music files. Built with Rust, [gpui](https://github.com/zed-industries/gpui) and [rodio](https://github.com/RustAudio/rodio).

## Install

There is no release yet: until v0.1.0 is published, [build from source](#build-from-source). After that, download from [GitHub Releases](https://github.com/codewithbalaji/musicfast/releases):

- **Linux `.tar.gz`:** unpack it, then edit `Exec=` in the `.desktop` file if you want a launcher.
- **Debian and Ubuntu `.deb`:** `sudo apt install ./musicfast_*.deb`. Built on Ubuntu 22.04, so it also runs on 24.04 and 26.04.
- **Windows `.zip`:** unzip and run `musicfast.exe`. The exe is not code-signed: SmartScreen may show "More info" → "Run anyway".

**Verify a download:** `sha256sum -c SHA256SUMS`, and `gh attestation verify <file> --repo codewithbalaji/musicfast`.

## Build from source

- **Linux (apt):** `sudo apt install build-essential pkg-config libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libasound2-dev`
- **Windows:** Rust (MSVC toolchain) and Visual Studio Build Tools with a Windows SDK.
- Then: `cargo build --release --locked`. The binary is `target/release/musicfast` (`musicfast --version` prints the version; on Windows use `.\musicfast.exe --version | Out-String`).

## Usage

- Menu → *Add folder…* (native picker; a path box appears if there is none, for example on WSLg) → click a track.
- The menu also has Library, playlists (New / Rename / Delete) and *Rescan library*.
- Right-click a row: add to a playlist, or move / remove in a playlist.
- Drag and drop: drop folders or audio files on the window. Library view adds the folder (or a file's folder); a playlist view also adds the tracks to that playlist. Dragging from Windows Explorer into a WSLg window probably doesn't work (not verified).
- « hides the left panel; the bottom bar then shows mini controls.
- Close the window with ✕: the process ends and the last state is saved.
- On start, volume, shuffle, repeat, panel, view and the last track and position are restored (paused, never autoplay).
- A second instance shows "Already running" and is read-only (nothing is written).
- `RUST_LOG=info` prints the audio host and each played or skipped file to the terminal (on Windows, in a debug build only: the release build has no console).

## Data and config

There is no config file. MusicFast keeps small JSON files in `~/.local/share/musicfast/` (Linux) or `%APPDATA%\musicfast\` (Windows). Set `MP_DATA_DIR` to an absolute path to use another folder.

Before 0.1.0 the app was called `rust-music-player`. On the first start, if the old folder exists and `musicfast` doesn't, it is moved over once, so your playlists stay. If both folders exist, MusicFast uses `musicfast`; the old one can be deleted. `MP_DATA_DIR` never triggers a move. Older builds don't see the moved data.

Music files are never modified. Symlinks are not followed when scanning.

## Known limits

- No macOS build.
- The Windows exe is unsigned.
- Under WSLg there is no native folder picker; a path box is shown instead.
- Ctrl+C or `kill` skips the final save; the position is then at most 20 s old.
- Symlinks are not followed when scanning.

## Development

- **Use `MP_DATA_DIR=/abs/scratch/dir` for dev runs**, so your own library is untouched.
- Checks: `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo deny check`.
- Real-file check: `cargo run --example audio_check -- <files>` plays, seeks and checks the track end.
- Debug UI driver (debug build only): `printf 'click label:Menu\nwait 500\nquit\n' | MP_DATA_DIR=/abs/scratch/dir GPUI_KIT_DRIVER=stdin cargo run --features driver`. Icon-only buttons have no label; click them by id: `collapse`, `expand`, `prev`, `play`, `next`, `shuffle`, `repeat`; with the panel collapsed the bottom bar has `mini-prev`, `mini-play`, `mini-next`. Menu items: `click "label:Add folder…"`. Rows: click by coordinates.
- **WSL without the -dev packages (dev only):** if `pkg-config --exists alsa xkbcommon-x11` fails and you can't `sudo`, use a gitignored `.cargo/config.toml` with local library paths and `LD_LIBRARY_PATH` / `ALSA_CONFIG_PATH`. Never ship binaries built this way.
- **Windows clone from `\\wsl$`:** if git reports "dubious ownership", run `git config --global --add safe.directory <path>`.

## Contributing and security

Read [CONTRIBUTING.md](CONTRIBUTING.md) first (the product boundaries decide what gets merged). Report vulnerabilities privately: see [SECURITY.md](SECURITY.md).

## Acknowledgements

Thanks to [gpui](https://github.com/zed-industries/gpui) (Zed), [gpui-kit](https://github.com/longbridge/gpui-kit) (Longbridge), [rodio](https://github.com/RustAudio/rodio), [cpal](https://github.com/RustAudio/cpal), [symphonia](https://github.com/pdeljanov/Symphonia), [lofty](https://github.com/Serial-ATA/lofty-rs) and [Lucide](https://lucide.dev) icons.

Screenshot music (all public domain (CC0) via FreePD, Internet Archive mirror):

- "Connecting Rainbows" by Kevin MacLeod
- "Nomadic Sunset" by Alexander Nakarada (the cover art "Bits & Pieces" is embedded in this track)
- "Parhelion" by Alexander Nakarada
- "River Meditation" by Jason Shaw
- "Stereotype News" by Rafael Krux

## License

[MIT](LICENSE). Third-party licences: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
