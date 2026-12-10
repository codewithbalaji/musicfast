use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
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
}

const EXTS: [&str; 5] = ["mp3", "flac", "ogg", "m4a", "wav"];
const MAX_ART: usize = 8 * 1024 * 1024;

fn read_track(p: &Path) -> Track {
    let mut t = Track {
        path: p.to_path_buf(),
        title: p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        ..Default::default()
    };
    let r = catch_unwind(AssertUnwindSafe(|| {
        Probe::open(p)?.options(ParseOptions::new().read_cover_art(false)).read()
    }));
    match r {
        Ok(Ok(f)) => {
            t.duration_ms = f.properties().duration().as_millis() as u64;
            if let Some(tag) = f.primary_tag().or_else(|| f.first_tag()) {
                if let Some(v) = tag.title() {
                    if !v.is_empty() {
                        t.title = v.into_owned();
                    }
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
pub fn scan(folders: &[PathBuf]) -> Vec<Track> {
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
            let ok_ext = p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)));
            if !ok_ext {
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
    let pic = tag.pictures().iter().find(|p| p.pic_type() == PictureType::CoverFront).or_else(|| tag.pictures().first())?;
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
        let t = scan(&[d.clone()]);
        assert_eq!(t.len(), 3);
        let mut titles: Vec<_> = t.iter().map(|t| t.title.as_str()).collect();
        titles.sort();
        assert_eq!(titles, ["a", "b", "c"]);
        for x in &t {
            let want = match x.title.as_str() { "a" => 2000, "b" => 3000, _ => 1000 };
            assert!(x.duration_ms.abs_diff(want) <= 1000, "{x:?}");
        }
    }

    #[test]
    fn scan_overlapping_folders_no_dupes() {
        let d = fixture("overlap");
        write_sine(&d.join("a.wav"), 1).unwrap();
        write_sine(&d.join("sub/c.wav"), 1).unwrap();
        assert_eq!(scan(&[d.clone(), d.join("sub")]).len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn scan_skips_non_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let d = fixture("utf8");
        write_sine(&d.join(std::ffi::OsStr::from_bytes(b"\xff.wav")), 1).unwrap();
        write_sine(&d.join("ok.wav"), 1).unwrap();
        let t = scan(&[d]);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].title, "ok");
    }

    #[cfg(unix)]
    #[test]
    fn scan_skips_symlink_and_fifo() {
        let d = fixture("special");
        write_sine(&d.join("real.wav"), 1).unwrap();
        std::os::unix::fs::symlink(d.join("real.wav"), d.join("link.wav")).unwrap();
        let ok = std::process::Command::new("mkfifo").arg(d.join("x.wav")).status().unwrap().success();
        assert!(ok);
        let t = scan(&[d]);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].title, "real");
    }

    #[test]
    fn broken_file_still_listed() {
        let d = fixture("broken");
        std::fs::write(d.join("bad.mp3"), b"not audio").unwrap();
        let t = scan(&[d]);
        assert_eq!((t.len(), t[0].title.as_str(), t[0].duration_ms), (1, "bad", 0));
    }
}
