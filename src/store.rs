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

const APP_DIR: &str = "musicfast";
// shortcut: migration from the pre-0.1.0 name; remove after a few releases.
const OLD_APP_DIR: &str = "rust-music-player";

pub fn data_dir() -> Option<PathBuf> {
    let env = std::env::var_os("MP_DATA_DIR")
        .map(PathBuf::from)
        .filter(|d| d.is_absolute());
    let plat = dirs::data_dir();
    let dir = match (&env, &plat) {
        // An absolute MP_DATA_DIR never migrates.
        (None, Some(p)) => {
            let new = p.join(APP_DIR);
            existing_or_new(migrate_dir(&p.join(OLD_APP_DIR), &new), new)
        }
        _ => resolve_dir(env.map(Into::into), plat)?,
    };
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// One-time move of the pre-rename data folder. Returns the folder to use this session.
/// `old` is only ever returned while it still exists and `new` doesn't.
fn migrate_dir(old: &Path, new: &Path) -> PathBuf {
    if std::fs::symlink_metadata(new).is_ok() {
        if old.is_dir() {
            log::info!(
                "both {} and {} exist; using the latter, old one left in place",
                old.display(),
                new.display()
            );
        }
        return new.to_path_buf();
    }
    if !old.is_dir() {
        return new.to_path_buf();
    }
    let Some(lock) = acquire_lock(old) else {
        log::warn!(
            "old data folder {} is busy; not moving it this session",
            old.display()
        );
        return fallback(old, new);
    };
    // Windows cannot rename a folder with an open handle inside.
    drop(lock);
    // Race: an old build could start between the drop and the rename (Linux: its saves then fail;
    // Windows: the rename fails and we fall back). If `new` appears meanwhile, the rename fails or
    // replaces only an empty folder. No data loss either way.
    match std::fs::rename(old, new) {
        Ok(()) => {
            log::info!("moved data folder {} -> {}", old.display(), new.display());
            new.to_path_buf()
        }
        Err(e) => {
            log::warn!("could not move data folder {}: {e}", old.display());
            fallback(old, new)
        }
    }
}

/// A racing instance may have moved `old` after `migrate_dir` chose it: never let `create_dir_all` recreate it.
fn existing_or_new(dir: PathBuf, new: PathBuf) -> PathBuf {
    if dir != new && !dir.is_dir() {
        new
    } else {
        dir
    }
}

/// `new`, unless `old` is still a folder and `new` doesn't exist. Never resurrects a vanished `old`.
fn fallback(old: &Path, new: &Path) -> PathBuf {
    if std::fs::symlink_metadata(new).is_ok() || !old.is_dir() {
        new
    } else {
        old
    }
    .to_path_buf()
}

/// The override counts only if non-empty and absolute; otherwise use the platform dir.
fn resolve_dir(env: Option<std::ffi::OsString>, platform: Option<PathBuf>) -> Option<PathBuf> {
    match env.map(PathBuf::from) {
        Some(d) if d.is_absolute() => Some(d),
        _ => Some(platform?.join(APP_DIR)),
    }
}

/// Keep the returned handle for the whole session; `None` means another instance holds it.
pub fn acquire_lock(dir: &Path) -> Option<File> {
    let f = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join("lock"))
        .ok()?;
    f.try_lock().ok()?;
    Some(f)
}

/// Returns (value, writable, warning).
pub fn load<T: Default + DeserializeOwned>(path: &Path) -> (T, bool, Option<String>) {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return (T::default(), true, None),
        Err(e) => {
            return (
                T::default(),
                false,
                Some(format!("Cannot read {}: {e}", path.display())),
            );
        }
    };
    match serde_json::from_slice(&bytes) {
        Ok(v) => (v, true, None),
        Err(e) => {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".corrupt-{secs}"));
            let dest = PathBuf::from(name);
            // Parse error: keep the original, start fresh. If the rename fails, don't overwrite it.
            let (writable, msg) = match std::fs::rename(path, &dest) {
                Ok(()) => (
                    true,
                    format!(
                        "{} was corrupt ({e}); saved as {}",
                        path.display(),
                        dest.display()
                    ),
                ),
                Err(r) => (
                    false,
                    format!(
                        "{} is corrupt ({e}) and could not be moved: {r}",
                        path.display()
                    ),
                ),
            };
            (T::default(), writable, Some(msg))
        }
    }
}

/// Atomic write. No-op when not writable. `bak_first` copies the existing file to `<file>.bak` first.
pub fn save<T: Serialize>(
    path: &Path,
    value: &T,
    writable: bool,
    bak_first: bool,
) -> std::io::Result<()> {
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
    if bak_first
        && path.exists()
        && let Err(e) = std::fs::copy(path, sibling(".bak"))
    {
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
        // Absolute on both OSes (a bare "/custom" has no drive letter on Windows).
        let base = std::env::temp_dir();
        let (plat, custom) = (base.join("plat"), base.join("custom"));
        let want = plat.join(APP_DIR);
        let r =
            |e: Option<&Path>| resolve_dir(e.map(|p| p.as_os_str().to_owned()), Some(plat.clone()));
        assert_eq!(r(Some(&custom)), Some(custom.clone()));
        assert_eq!(r(Some(Path::new(""))), Some(want.clone()));
        assert_eq!(r(Some(Path::new("rel/dir"))), Some(want.clone()));
        assert_eq!(r(None), Some(want));
        assert_eq!(resolve_dir(None, None), None);
    }

    fn pair(name: &str) -> (PathBuf, PathBuf) {
        let d = tmp(name);
        (d.join("old"), d.join("new"))
    }

    #[test]
    fn migrate_moves_old_when_new_missing() {
        let (old, new) = pair("mig-move");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("playlists.json"), b"P").unwrap();
        assert_eq!(migrate_dir(&old, &new), new);
        assert_eq!(std::fs::read(new.join("playlists.json")).unwrap(), b"P");
        assert!(!old.exists());
    }

    #[test]
    fn migrate_keeps_both_when_new_exists() {
        let (old, new) = pair("mig-both");
        for (d, c) in [(&old, b"O"), (&new, b"N")] {
            std::fs::create_dir(d).unwrap();
            std::fs::write(d.join("f"), c).unwrap();
        }
        assert_eq!(migrate_dir(&old, &new), new);
        assert_eq!(std::fs::read(old.join("f")).unwrap(), b"O");
        assert_eq!(std::fs::read(new.join("f")).unwrap(), b"N");
    }

    #[test]
    fn migrate_noop_when_no_old() {
        let (old, new) = pair("mig-none");
        assert_eq!(migrate_dir(&old, &new), new);
        assert!(!new.exists() && !old.exists());
    }

    #[test]
    fn migrate_skips_when_old_locked() {
        let (old, new) = pair("mig-locked");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("f"), b"O").unwrap();
        let _held = acquire_lock(&old).unwrap();
        assert_eq!(migrate_dir(&old, &new), old);
        assert_eq!(std::fs::read(old.join("f")).unwrap(), b"O");
        assert!(!new.exists());
    }

    #[test]
    fn migrate_ignores_old_file() {
        let (old, new) = pair("mig-file");
        std::fs::write(&old, b"x").unwrap();
        assert_eq!(migrate_dir(&old, &new), new);
        assert_eq!(std::fs::read(&old).unwrap(), b"x");
    }

    #[test]
    fn existing_or_new_never_picks_vanished_old() {
        let (old, new) = pair("mig-vanished");
        assert_eq!(existing_or_new(old.clone(), new.clone()), new);
        std::fs::create_dir(&old).unwrap();
        assert_eq!(existing_or_new(old.clone(), new.clone()), old);
        assert_eq!(existing_or_new(new.clone(), new.clone()), new);
    }

    #[test]
    fn fallback_never_returns_missing_old() {
        let (old, new) = pair("mig-fallback");
        assert_eq!(fallback(&old, &new), new);
        assert!(!old.exists());
        std::fs::create_dir(&old).unwrap();
        assert_eq!(fallback(&old, &new), old);
        std::fs::create_dir(&new).unwrap();
        assert_eq!(fallback(&old, &new), new);
    }

    #[cfg(unix)]
    #[test]
    fn migrate_unlockable_old_writes_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let (old, new) = pair("mig-ro");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("f"), b"O").unwrap();
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o555)).unwrap();
        if std::fs::write(old.join("probe"), b"").is_ok() {
            println!("skipped: running as root");
            std::fs::remove_file(old.join("probe")).unwrap();
            return;
        }
        let r = migrate_dir(&old, &new);
        let lock_made = old.join("lock").exists();
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(r, old);
        assert!(!lock_made && !new.exists());
        assert_eq!(std::fs::read(old.join("f")).unwrap(), b"O");
    }

    #[test]
    fn roundtrip() {
        let d = tmp("roundtrip");
        let s = State {
            volume: 0.3,
            shuffle: true,
            repeat: Repeat::All,
            view: View::Playlist(2),
            current: Some("a.mp3".into()),
            position_ms: 9,
            ..State::default()
        };
        save(&d.join("s.json"), &s, true, false).unwrap();
        assert_eq!(load::<State>(&d.join("s.json")), (s, true, None));
        let l = Library {
            folders: vec!["/m".into()],
            tracks: vec![Track {
                path: "/m/a.mp3".into(),
                title: "t".into(),
                track_no: Some(1),
                duration_ms: 5,
                ..Default::default()
            }],
            ..Default::default()
        };
        save(&d.join("l.json"), &l, true, false).unwrap();
        assert_eq!(load::<Library>(&d.join("l.json")).0, l);
        let p = Playlists::default();
        save(&d.join("p.json"), &p, true, false).unwrap();
        assert_eq!(load::<Playlists>(&d.join("p.json")).0, p);
    }

    #[test]
    fn missing_file_is_default_writable() {
        let d = tmp("missing");
        assert_eq!(
            load::<State>(&d.join("x.json")),
            (State::default(), true, None)
        );
    }

    #[test]
    fn corrupt_file_kept() {
        let d = tmp("corrupt");
        let f = d.join("s.json");
        std::fs::write(&f, b"{not json").unwrap();
        let (v, w, warn) = load::<State>(&f);
        assert_eq!(v, State::default());
        assert!(w && warn.is_some() && !f.exists());
        let kept: Vec<_> = std::fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.to_string_lossy().contains(".corrupt-"))
            .collect();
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
        save(
            &f,
            &State {
                volume: 0.1,
                ..State::default()
            },
            true,
            false,
        )
        .unwrap();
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
