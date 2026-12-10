# rust-music-player

Local desktop music player (gpui-kit + rodio). Linux and Windows. No cloud, no network.

## Build dependencies
- **Linux (apt):** `sudo apt install libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libasound2-dev`
- **Windows:** Rust (MSVC toolchain) + Visual Studio Build Tools. Build with `cargo build --release --locked`.

## Run
`cargo run --release` (Windows: `cargo run --release --locked`; the release build has no console window).
- **Use:** Menu → *Add folder…* (native picker; a path box appears if there is none, e.g. on WSLg) → click a track. Menu also has Library, playlists (New / Rename / Delete) and *Rescan library*. Right-click a row: add to a playlist, or move / remove in a playlist. « hides the left panel.
- **Stop:** close the window with ✕ (the process ends and the last state is saved).
- **Last session:** volume, shuffle, repeat, panel, view and the last track + position are restored on start (paused, never autoplay).
- **Second instance:** shows "Already running" and is read-only (nothing is written).
- **Logs:** `RUST_LOG=info` (debug build or terminal) prints the audio host and each played / skipped file.
- **Real-file check:** `cargo run --example audio_check -- <files>` plays, seeks (playing and paused) and checks the track end.

Debug UI driver (debug build only): `printf 'click label:Menu\nwait 500\nquit\n' | GPUI_KIT_DRIVER=stdin cargo run --features driver`
Icon-only buttons have no label; click them by id: `collapse`, `expand`, `prev`, `play`, `next`, `shuffle`, `repeat`. Menu items: `click "label:Add folder…"`. Rows: click by coordinates.

## WSL without the -dev packages (dev only)
If `pkg-config --exists alsa xkbcommon-x11` fails and you can't `sudo`, use a gitignored `.cargo/config.toml`
with local library paths (see the lab POC `mp-001-poc`) plus its `run.sh` `LD_LIBRARY_PATH` / `ALSA_CONFIG_PATH`.
**Dev only. Never ship binaries built this way.**

## Windows clone from `\\wsl$`
If git reports "dubious ownership": `git config --global --add safe.directory <path>`.

## Data and config
There is no config file. JSON files in `~/.local/share/rust-music-player/` (Linux) or `%APPDATA%\rust-music-player\` (Windows);
`MP_DATA_DIR` overrides. Symlinks are not followed when scanning. Music files are never modified.
