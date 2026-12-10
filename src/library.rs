use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, PictureType};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use walkdir::WalkDir;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_no: Option<u32>,
    pub duration_ms: u64,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Library {
    pub folders: Vec<PathBuf>,
    pub tracks: Vec<Track>,
    // shortcut: extra_files are never pruned; add removal if a remove-folder feature lands.
    pub extra_files: Vec<PathBuf>,
}

const EXTS: [&str; 5] = ["mp3", "flac", "ogg", "m4a", "wav"];
pub fn is_audio(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

#[derive(Debug, Default, PartialEq)]
pub struct Dropped {
    pub dirs: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
    pub skipped: usize,
    /// A dropped folder was a filesystem/drive root (refused: a scan would walk the whole disk).
    pub root: bool,
}

/// `/`, `C:\`, `\\?\C:\`, UNC share roots: `Path::parent` is None for all of them (std parses by platform).
pub fn is_root(p: &Path) -> bool {
    p.parent().is_none()
}

/// Sorts dropped paths into folders and audio files (checked on the canonical target); the rest is skipped.
pub fn classify(paths: &[PathBuf]) -> Dropped {
    let mut d = Dropped::default();
    for p in paths {
        let canon = if p.is_absolute() {
            std::fs::canonicalize(p)
                .ok()
                .filter(|c| c.to_str().is_some())
        } else {
            None
        };
        let Some(c) = canon else {
            d.skipped += 1;
            continue;
        };
        let md = std::fs::metadata(&c);
        let list = if md.as_ref().is_ok_and(|m| m.is_dir()) {
            if is_root(&c) {
                d.root = true;
                continue;
            }
            &mut d.dirs
        } else if md.is_ok_and(|m| m.is_file()) && is_audio(&c) {
            &mut d.files
        } else {
            d.skipped += 1;
            continue;
        };
        if !list.contains(&c) {
            list.push(c);
        }
    }
    d
}

const MAX_ART: usize = 8 * 1024 * 1024;

fn read_track(p: &Path) -> Track {
    let mut t = Track {
        path: p.to_path_buf(),
        title: p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        ..Default::default()
    };
    let r = catch_unwind(AssertUnwindSafe(|| {
        Probe::open(p)?
            .options(ParseOptions::new().read_cover_art(false))
            .read()
    }));
    match r {
        Ok(Ok(f)) => {
            t.duration_ms = f.properties().duration().as_millis() as u64;
            if let Some(tag) = f.primary_tag().or_else(|| f.first_tag()) {
                if let Some(v) = tag.title()
                    && !v.is_empty()
                {
                    t.title = v.into_owned();
                }
                t.artist = tag.artist().map(|v| v.into_owned()).unwrap_or_default();
                t.album = tag.album().map(|v| v.into_owned()).unwrap_or_default();
                t.track_no = tag.track();
            }
        }
        Ok(Err(e)) => log::warn!("tags unreadable {}: {e}", p.display()),
        Err(_) => log::warn!("tag parser panicked on {}", p.display()),
    }
    t
}

/// Walks folders (no symlinks, regular files only), keeps stored paths UTF-8, dedupes and sorts.
/// `files` are single audio files; they never go through WalkDir (a folder there is ignored).
pub fn scan(folders: &[PathBuf], files: &[PathBuf]) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for f in folders {
        for entry in WalkDir::new(f).follow_links(false) {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    log::warn!("scan: {e}");
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path();
            if !is_audio(p) {
                continue;
            }
            if p.to_str().is_none() {
                log::warn!("scan: skipping non-UTF-8 path {}", p.display());
                continue;
            }
            if seen.insert(p.to_path_buf()) {
                out.push(read_track(p));
            }
        }
    }
    for p in files {
        // A missing file (unplugged drive) is skipped silently.
        let Ok(m) = std::fs::metadata(p) else {
            continue;
        };
        if !p.is_absolute() || !is_audio(p) || p.to_str().is_none() || !m.is_file() {
            log::warn!("scan: skipping extra file {}", p.display());
            continue;
        }
        if seen.insert(p.clone()) {
            out.push(read_track(p));
        }
    }
    out.sort_by(|a, b| {
        (&a.artist, &a.album, a.track_no, &a.path).cmp(&(&b.artist, &b.album, b.track_no, &b.path))
    });
    out
}

/// Front cover (else first picture) as (format, bytes); None if missing, >8 MiB or not JPEG/PNG.
pub fn read_art(path: &Path) -> Option<(gpui::ImageFormat, Vec<u8>)> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let f = catch_unwind(|| lofty::read_from_path(path)).ok()?.ok()?;
    let tag = f.primary_tag().or_else(|| f.first_tag())?;
    let pic = tag
        .pictures()
        .iter()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| tag.pictures().first())?;
    if pic.data().len() > MAX_ART {
        return None;
    }
    let fmt = match pic.mime_type()? {
        MimeType::Jpeg => gpui::ImageFormat::Jpeg,
        MimeType::Png => gpui::ImageFormat::Png,
        _ => return None,
    };
    Some((fmt, pic.data().to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::write_sine;

    fn fixture(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mp-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        d
    }

    #[test]
    fn scan_finds_audio_only() {
        let d = fixture("scan");
        write_sine(&d.join("a.wav"), 2).unwrap();
        write_sine(&d.join("b.WAV"), 3).unwrap();
        write_sine(&d.join("sub/c.wav"), 1).unwrap();
        std::fs::write(d.join("n.txt"), b"x").unwrap();
        let t = scan(std::slice::from_ref(&d), &[]);
        assert_eq!(t.len(), 3);
        let mut titles: Vec<_> = t.iter().map(|t| t.title.as_str()).collect();
        titles.sort();
        assert_eq!(titles, ["a", "b", "c"]);
        for x in &t {
            let want = match x.title.as_str() {
                "a" => 2000,
                "b" => 3000,
                _ => 1000,
            };
            assert!(x.duration_ms.abs_diff(want) <= 1000, "{x:?}");
        }
    }

    #[test]
    fn scan_overlapping_folders_no_dupes() {
        let d = fixture("overlap");
        write_sine(&d.join("a.wav"), 1).unwrap();
        write_sine(&d.join("sub/c.wav"), 1).unwrap();
        assert_eq!(scan(&[d.clone(), d.join("sub")], &[]).len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn scan_skips_non_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let d = fixture("utf8");
        write_sine(&d.join(std::ffi::OsStr::from_bytes(b"\xff.wav")), 1).unwrap();
        write_sine(&d.join("ok.wav"), 1).unwrap();
        let t = scan(&[d], &[]);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].title, "ok");
    }

    #[cfg(unix)]
    #[test]
    fn scan_skips_symlink_and_fifo() {
        let d = fixture("special");
        write_sine(&d.join("real.wav"), 1).unwrap();
        std::os::unix::fs::symlink(d.join("real.wav"), d.join("link.wav")).unwrap();
        let ok = std::process::Command::new("mkfifo")
            .arg(d.join("x.wav"))
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let t = scan(&[d], &[]);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].title, "real");
    }

    #[test]
    fn broken_file_still_listed() {
        let d = fixture("broken");
        std::fs::write(d.join("bad.mp3"), b"not audio").unwrap();
        let t = scan(&[d], &[]);
        assert_eq!(
            (t.len(), t[0].title.as_str(), t[0].duration_ms),
            (1, "bad", 0)
        );
    }

    #[test]
    fn is_audio_case_insensitive() {
        assert!(is_audio(Path::new("/a/B.MP3")) && is_audio(Path::new("x.flac")));
        assert!(!is_audio(Path::new("/a/noext")) && !is_audio(Path::new("/a/n.txt")));
    }

    #[test]
    // The mutations of `input` and `skipped` are unix-only.
    #[cfg_attr(not(unix), allow(unused_mut))]
    fn classify_sorts_and_skips() {
        let d = std::fs::canonicalize(fixture("classify")).unwrap();
        write_sine(&d.join("a.wav"), 1).unwrap();
        std::fs::write(d.join("b.MP3"), b"x").unwrap();
        std::fs::write(d.join("n.txt"), b"x").unwrap();
        let mut input = vec![
            d.join("sub"),
            d.join("a.wav"),
            d.join("b.MP3"),
            d.join("n.txt"),
            d.join("missing.mp3"),
            PathBuf::from("rel.mp3"),
            d.join("a.wav"),
        ];
        let mut skipped = 3;
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            input.push(d.join(std::ffi::OsStr::from_bytes(b"\xff.mp3")));
            std::fs::write(d.join(std::ffi::OsStr::from_bytes(b"\xff.mp3")), b"x").unwrap();
            std::os::unix::fs::symlink(d.join("n.txt"), d.join("l.mp3")).unwrap();
            input.push(d.join("l.mp3"));
            let ok = std::process::Command::new("mkfifo")
                .arg(d.join("f.mp3"))
                .status()
                .unwrap()
                .success();
            assert!(ok);
            input.push(d.join("f.mp3"));
            skipped += 3;
        }
        let r = classify(&input);
        assert_eq!(
            r,
            Dropped {
                dirs: vec![d.join("sub")],
                files: vec![d.join("a.wav"), d.join("b.MP3")],
                skipped,
                root: false
            }
        );
    }

    #[test]
    fn root_folder_is_refused() {
        #[cfg(unix)]
        let root = PathBuf::from("/");
        #[cfg(windows)]
        let root = PathBuf::from(std::env::var("SystemDrive").unwrap_or("C:".into()) + "\\");
        let r = classify(std::slice::from_ref(&root));
        assert_eq!((r.dirs.len(), r.skipped, r.root), (0, 0, true));
        assert!(is_root(&root) && !is_root(&std::env::temp_dir().join("x")));
    }

    #[cfg(windows)]
    #[test]
    fn windows_root_forms() {
        for s in [r"C:\", r"\\?\C:\", r"\\srv\share\", r"\\?\UNC\srv\share\"] {
            assert!(is_root(Path::new(s)), "{s}");
        }
        assert!(!is_root(Path::new(r"C:\Music")) && !is_root(Path::new(r"\\srv\share\Music")));
    }

    #[test]
    fn scan_extra_files_never_walk() {
        let d = std::fs::canonicalize(fixture("extra")).unwrap();
        let (a, o) = (d.join("a"), d.join("o"));
        std::fs::create_dir_all(a.join("x")).unwrap();
        std::fs::create_dir_all(o.join("deep")).unwrap();
        write_sine(&a.join("in.wav"), 1).unwrap();
        write_sine(&o.join("out.wav"), 1).unwrap();
        write_sine(&o.join("deep/d.wav"), 1).unwrap();
        #[allow(unused_mut)]
        let mut files = vec![
            o.join("out.wav"),
            a.join("in.wav"),
            o.join("out.wav"),
            o.join("deep"),
            o.join("missing.wav"),
            PathBuf::from("rel.wav"),
        ];
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&o, d.join("lnk.wav")).unwrap();
            files.push(d.join("lnk.wav"));
        }
        let t = scan(std::slice::from_ref(&a), &files);
        let mut names: Vec<_> = t.iter().map(|t| t.title.as_str()).collect();
        names.sort();
        assert_eq!(names, ["in", "out"]);
    }

    #[test]
    fn extra_files_serde_default() {
        let l: Library = serde_json::from_str(r#"{"folders":[],"tracks":[]}"#).unwrap();
        assert!(l.extra_files.is_empty());
        let l = Library {
            extra_files: vec!["/a.mp3".into()],
            ..Default::default()
        };
        assert_eq!(
            serde_json::from_str::<Library>(&serde_json::to_string(&l).unwrap()).unwrap(),
            l
        );
    }
}
