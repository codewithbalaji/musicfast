# Changelog

All notable changes to MusicFast are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project aims to follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-10

### Added

- Add folders and scan them for MP3, FLAC, Ogg Vorbis, WAV and MP4/M4A files.
- Play, pause, next, previous, seek and volume; shuffle and repeat.
- Playlists: new, rename, delete; add, move and remove tracks.
- Cover art and tags.
- Collapsible left panel with mini controls in the bottom bar.
- The last session (volume, shuffle, repeat, view, track and position) is restored, paused.
- A second instance starts read-only ("Already running").
- Drag and drop: drop folders or audio files on the window to add them to the library, or to the open playlist.
- Dialogs (new, rename, delete playlist; add folder) show OK and Cancel buttons.
- Linux (X11 and Wayland) and Windows builds; `--version`; app icon.

### Changed

- UI polish: slider styling, bolder now-playing text, larger rows, mode icons, and a left panel that fills the window height.
- Renamed from `rust-music-player` to `musicfast`. The data folder moves once to `musicfast` (`MP_DATA_DIR` is unaffected); older builds won't see the moved data.

[Unreleased]: https://github.com/codewithbalaji/musicfast/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/codewithbalaji/musicfast/releases/tag/v0.1.0
