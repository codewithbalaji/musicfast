use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[cfg(test)]
use crate::library::Track;

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq)]
pub enum View {
    #[default]
    Library,
    Playlist(u64),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct State {
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub left_collapsed: bool,
    pub view: View,
    pub current: Option<PathBuf>,
    pub position_ms: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            volume: 0.8,
            shuffle: false,
            repeat: Repeat::Off,
            left_collapsed: false,
            view: View::Library,
            current: None,
            position_ms: 0,
        }
    }
}

pub fn data_dir() -> Option<PathBuf> {
    let dir = resolve_dir(std::env::var_os("MP_DATA_DIR"), dirs::data_dir())?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// The override counts only if non-empty and absolute; otherwise use the platform dir.
fn resolve_dir(env: Option<std::ffi::OsString>, platform: Option<PathBuf>) -> Option<PathBuf> {
    match env.map(PathBuf::from) {
        Some(d) if d.is_absolute() => Some(d),
        _ => Some(platform?.join("rust-music-player")),
    }
}

/// Keep the returned handle for the whole session; `None` means another instance holds it.
pub fn acquire_lock(dir: &Path) -> Option<File> {
    let f = OpenOptions::new().create(true).write(true).truncate(false).open(dir.join("lock")).ok()?;
    f.try_lock().ok()?;
    Some(f)
}

/// Returns (value, writable, warning).
pub fn load<T: Default + DeserializeOwned>(path: &Path) -> (T, bool, Option<String>) {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return (T::default(), true, None),
        Err(e) => return (T::default(), false, Some(format!("Cannot read {}: {e}", path.display()))),
    };
    match serde_json::from_slice(&bytes) {
        Ok(v) => (v, true, None),
        Err(e) => {
            let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".corrupt-{secs}"));
            let dest = PathBuf::from(name);
            // Parse error: keep the original, start fresh. If the rename fails, don't overwrite it.
            let (writable, msg) = match std::fs::rename(path, &dest) {
                Ok(()) => (true, format!("{} was corrupt ({e}); saved as {}", path.display(), dest.display())),
                Err(r) => (false, format!("{} is corrupt ({e}) and could not be moved: {r}", path.display())),
            };
            (T::default(), writable, Some(msg))
        }
    }
}

/// Atomic write. No-op when not writable. `bak_first` copies the existing file to `<file>.bak` first.
pub fn save<T: Serialize>(path: &Path, value: &T, writable: bool, bak_first: bool) -> std::io::Result<()> {
    if !writable {
        return Ok(());
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
    let sibling = |ext: &str| {
        let mut n = path.as_os_str().to_owned();
        n.push(ext);
        PathBuf::from(n)
    };
    let tmp = sibling(".tmp");
    let mut f = File::create(&tmp)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    drop(f);
    if bak_first && path.exists()
        && let Err(e) = std::fs::copy(path, sibling(".bak")) {
            log::warn!("could not back up {}: {e}", path.display());
        }
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{library::Library, playlists::Playlists};

    pub fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mp-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn data_dir_override_must_be_absolute() {
        let plat = Some(PathBuf::from("/plat"));
        let r = |e: Option<&str>| resolve_dir(e.map(Into::into), plat.clone());
        assert_eq!(r(Some("/custom")), Some("/custom".into()));
        assert_eq!(r(Some("")), Some("/plat/rust-music-player".into()));
        assert_eq!(r(Some("rel/dir")), Some("/plat/rust-music-player".into()));
        assert_eq!(r(None), Some("/plat/rust-music-player".into()));
        assert_eq!(resolve_dir(None, None), None);
    }

    #[test]
    fn roundtrip() {
        let d = tmp("roundtrip");
        let s = State { volume: 0.3, shuffle: true, repeat: Repeat::All, view: View::Playlist(2), current: Some("a.mp3".into()), position_ms: 9, ..State::default() };
        save(&d.join("s.json"), &s, true, false).unwrap();
        assert_eq!(load::<State>(&d.join("s.json")), (s, true, None));
        let l = Library { folders: vec!["/m".into()], tracks: vec![Track { path: "/m/a.mp3".into(), title: "t".into(), track_no: Some(1), duration_ms: 5, ..Default::default() }], ..Default::default() };
        save(&d.join("l.json"), &l, true, false).unwrap();
        assert_eq!(load::<Library>(&d.join("l.json")).0, l);
        let p = Playlists::default();
        save(&d.join("p.json"), &p, true, false).unwrap();
        assert_eq!(load::<Playlists>(&d.join("p.json")).0, p);
    }

    #[test]
    fn missing_file_is_default_writable() {
        let d = tmp("missing");
        assert_eq!(load::<State>(&d.join("x.json")), (State::default(), true, None));
    }

    #[test]
    fn corrupt_file_kept() {
        let d = tmp("corrupt");
        let f = d.join("s.json");
        std::fs::write(&f, b"{not json").unwrap();
        let (v, w, warn) = load::<State>(&f);
        assert_eq!(v, State::default());
        assert!(w && warn.is_some() && !f.exists());
        let kept: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().contains(".corrupt-")).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read(&kept[0]).unwrap(), b"{not json");
    }

    #[test]
    fn read_only_save_is_noop() {
        let d = tmp("ro");
        let f = d.join("s.json");
        std::fs::write(&f, b"old").unwrap();
        save(&f, &State::default(), false, true).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"old");
        assert!(!d.join("s.json.bak").exists());
    }

    #[test]
    fn bak_only_first_save() {
        let d = tmp("bak");
        let f = d.join("p.json");
        std::fs::write(&f, b"original").unwrap();
        save(&f, &State::default(), true, true).unwrap();
        assert_eq!(std::fs::read(d.join("p.json.bak")).unwrap(), b"original");
        save(&f, &State { volume: 0.1, ..State::default() }, true, false).unwrap();
        assert_eq!(std::fs::read(d.join("p.json.bak")).unwrap(), b"original");
    }

    #[test]
    fn leftover_tmp_ignored() {
        let d = tmp("tmpfile");
        let f = d.join("s.json");
        std::fs::write(d.join("s.json.tmp"), b"junk").unwrap();
        assert_eq!(load::<State>(&f).0, State::default());
        save(&f, &State::default(), true, false).unwrap();
        assert_eq!(load::<State>(&f).0, State::default());
    }

    #[test]
    fn second_lock_fails_while_held() {
        let d = tmp("lock");
        let first = acquire_lock(&d).expect("first lock");
        assert!(acquire_lock(&d).is_none());
        drop(first);
        assert!(acquire_lock(&d).is_some());
    }
}
