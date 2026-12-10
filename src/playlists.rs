use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::library::Track;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Playlist {
    pub id: u64,
    pub name: String,
    pub tracks: Vec<PathBuf>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Playlists {
    pub next_id: u64,
    pub lists: Vec<Playlist>,
}

impl Playlists {
    pub fn get(&self, id: u64) -> Option<&Playlist> {
        self.lists.iter().find(|l| l.id == id)
    }

    fn get_mut(&mut self, id: u64) -> Option<&mut Playlist> {
        self.lists.iter_mut().find(|l| l.id == id)
    }

    fn clean(name: &str) -> Result<String, String> {
        // Drop control, bidi and zero-width characters (they can disguise a name); cap the length.
        let n: String = name
            .chars()
            .filter(|c| !c.is_control() && !matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'))
            .collect();
        let n: String = n
            .trim()
            .chars()
            .take(100)
            .collect::<String>()
            .trim_end()
            .to_string();
        if n.is_empty() {
            return Err("Playlist name is empty".into());
        }
        Ok(n)
    }

    fn name_taken(&self, name: &str, except: Option<u64>) -> bool {
        self.lists
            .iter()
            .any(|l| Some(l.id) != except && l.name.to_lowercase() == name.to_lowercase())
    }

    pub fn create(&mut self, name: &str) -> Result<u64, String> {
        let name = Self::clean(name)?;
        if self.name_taken(&name, None) {
            return Err("A playlist with that name exists".into());
        }
        // ids start at 1 and are never reused, even if next_id was loaded as 0.
        let max = self.lists.iter().map(|l| l.id).max().unwrap_or(0);
        let id = self
            .next_id
            .max(max.checked_add(1).ok_or("Too many playlists")?);
        self.next_id = id.checked_add(1).ok_or("Too many playlists")?;
        self.lists.push(Playlist {
            id,
            name,
            tracks: vec![],
        });
        Ok(id)
    }

    pub fn rename(&mut self, id: u64, name: &str) -> Result<(), String> {
        let name = Self::clean(name)?;
        if self.name_taken(&name, Some(id)) {
            return Err("A playlist with that name exists".into());
        }
        self.get_mut(id).ok_or("No such playlist")?.name = name;
        Ok(())
    }

    pub fn delete(&mut self, id: u64) {
        if let Some(i) = self.lists.iter().position(|l| l.id == id) {
            self.lists.remove(i);
        }
    }

    /// False if the playlist is missing or already has the track.
    pub fn add(&mut self, id: u64, path: PathBuf) -> bool {
        match self.get_mut(id) {
            Some(l) if !l.tracks.contains(&path) => {
                l.tracks.push(path);
                true
            }
            _ => false,
        }
    }

    /// Adds paths in order, skipping ones already present (one HashSet: O(n) for big drops); true if any were added.
    pub fn add_many(&mut self, id: u64, paths: impl IntoIterator<Item = PathBuf>) -> bool {
        let Some(l) = self.get_mut(id) else {
            return false;
        };
        let mut have: HashSet<PathBuf> = l.tracks.iter().cloned().collect();
        let before = l.tracks.len();
        l.tracks
            .extend(paths.into_iter().filter(|p| have.insert(p.clone())));
        l.tracks.len() != before
    }

    /// Adds library tracks under `dir` (component-wise) in library order; true if any were added.
    pub fn add_under(&mut self, id: u64, dir: &Path, tracks: &[Track]) -> bool {
        self.add_many(
            id,
            tracks
                .iter()
                .filter(|t| t.path.starts_with(dir))
                .map(|t| t.path.clone()),
        )
    }

    /// The three edits below return true only when something changed.
    pub fn remove(&mut self, id: u64, idx: usize) -> bool {
        match self.get_mut(id) {
            Some(l) if idx < l.tracks.len() => {
                l.tracks.remove(idx);
                true
            }
            _ => false,
        }
    }

    pub fn move_up(&mut self, id: u64, idx: usize) -> bool {
        match self.get_mut(id) {
            Some(l) if idx > 0 && idx < l.tracks.len() => {
                l.tracks.swap(idx, idx - 1);
                true
            }
            _ => false,
        }
    }

    pub fn move_down(&mut self, id: u64, idx: usize) -> bool {
        match self.get_mut(id) {
            Some(l) if idx + 1 < l.tracks.len() => {
                l.tracks.swap(idx, idx + 1);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn create_rename_delete() {
        let mut ps = Playlists::default();
        assert!(ps.create("  ").is_err());
        let a = ps.create("  Mix ").unwrap();
        assert_eq!(ps.get(a).unwrap().name, "Mix");
        let b = ps.create("B").unwrap();
        assert_ne!(a, b);
        assert!(ps.rename(a, " ").is_err());
        assert!(ps.rename(99, "x").is_err());
        ps.rename(a, " New ").unwrap();
        assert_eq!(ps.get(a).unwrap().name, "New");
        ps.delete(a);
        assert!(ps.get(a).is_none());
        assert_ne!(ps.create("C").unwrap(), a); // ids not reused
        ps.delete(99);
    }

    #[test]
    fn create_id_overflow_is_err() {
        let mut ps = Playlists {
            next_id: u64::MAX,
            lists: vec![],
        };
        assert_eq!(ps.create("A"), Err("Too many playlists".to_string()));
        assert!(ps.lists.is_empty());
    }

    #[test]
    fn add_remove_no_dupes() {
        let mut ps = Playlists::default();
        let id = ps.create("A").unwrap();
        assert!(ps.add(id, p("a")));
        assert!(!ps.add(id, p("a")));
        assert!(!ps.add(99, p("a")));
        ps.remove(id, 5);
        ps.remove(99, 0);
        assert_eq!(ps.get(id).unwrap().tracks.len(), 1);
        ps.remove(id, 0);
        assert!(ps.get(id).unwrap().tracks.is_empty());
    }

    #[test]
    fn moves_and_edges() {
        let mut ps = Playlists::default();
        let id = ps.create("A").unwrap();
        for s in ["a", "b", "c"] {
            ps.add(id, p(s));
        }
        ps.move_up(id, 0);
        ps.move_down(id, 2);
        ps.move_up(id, 9);
        ps.move_down(id, 9);
        assert_eq!(ps.get(id).unwrap().tracks, vec![p("a"), p("b"), p("c")]);
        ps.move_up(id, 2);
        assert_eq!(ps.get(id).unwrap().tracks, vec![p("a"), p("c"), p("b")]);
        ps.move_down(id, 0);
        assert_eq!(ps.get(id).unwrap().tracks, vec![p("c"), p("a"), p("b")]);
    }

    #[test]
    fn names_are_cleaned_and_unique() {
        let mut p = Playlists::default();
        assert_eq!(
            p.create("a\nb\u{202E}c")
                .map(|id| p.get(id).unwrap().name.clone()),
            Ok("abc".to_string())
        );
        let long = "x".repeat(500);
        let id = p.create(&long).unwrap();
        assert_eq!(p.get(id).unwrap().name.chars().count(), 100);
        assert!(p.create("ABC").is_err());
        assert!(p.rename(id, "Abc").is_err());
        assert!(p.rename(id, "x").is_ok());
        assert!(p.create("\u{200B} ").is_err());
    }

    #[test]
    fn noop_edits_return_false_and_delete_takes_first_only() {
        let mut p = Playlists {
            next_id: 5,
            lists: vec![
                Playlist {
                    id: 1,
                    name: "a".into(),
                    tracks: vec!["x".into(), "y".into()],
                },
                Playlist {
                    id: 1,
                    name: "b".into(),
                    tracks: vec![],
                },
            ],
        };
        assert!(!p.move_up(1, 0) && !p.move_down(1, 1) && !p.remove(1, 2) && !p.remove(9, 0));
        assert!(p.move_up(1, 1) && p.move_down(1, 0) && p.remove(1, 0));
        p.delete(1);
        assert_eq!(p.lists.len(), 1);
    }

    #[test]
    fn add_under_matches_components() {
        let t = |s: &str| Track {
            path: p(s),
            ..Default::default()
        };
        let tracks = [t("/m/a/1.mp3"), t("/m/ab/2.mp3"), t("/m/a/s/3.mp3")];
        let mut ps = Playlists::default();
        let id = ps.create("A").unwrap();
        assert!(ps.add_under(id, Path::new("/m/a"), &tracks));
        assert_eq!(
            ps.get(id).unwrap().tracks,
            vec![p("/m/a/1.mp3"), p("/m/a/s/3.mp3")]
        );
        assert!(!ps.add_under(id, Path::new("/m/a"), &tracks));
        assert!(!ps.add_under(99, Path::new("/m/a"), &tracks));
        assert!(ps.add_many(id, [p("/m/a/1.mp3"), p("/z"), p("/z"), p("/y")]));
        assert_eq!(ps.get(id).unwrap().tracks[2..], [p("/z"), p("/y")]);
    }
}
