use std::path::PathBuf;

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

#[allow(dead_code)] // playlist UI lands in step 7
impl Playlists {
    pub fn get(&self, id: u64) -> Option<&Playlist> {
        self.lists.iter().find(|l| l.id == id)
    }

    fn get_mut(&mut self, id: u64) -> Option<&mut Playlist> {
        self.lists.iter_mut().find(|l| l.id == id)
    }

    fn clean(name: &str) -> Result<String, String> {
        let n = name.trim();
        if n.is_empty() {
            return Err("Playlist name is empty".into());
        }
        Ok(n.to_string())
    }

    pub fn create(&mut self, name: &str) -> Result<u64, String> {
        let name = Self::clean(name)?;
        // ids start at 1 and are never reused, even if next_id was loaded as 0.
        let max = self.lists.iter().map(|l| l.id).max().unwrap_or(0);
        let id = self.next_id.max(max.checked_add(1).ok_or("Too many playlists")?);
        self.next_id = id.checked_add(1).ok_or("Too many playlists")?;
        self.lists.push(Playlist { id, name, tracks: vec![] });
        Ok(id)
    }

    pub fn rename(&mut self, id: u64, name: &str) -> Result<(), String> {
        let name = Self::clean(name)?;
        self.get_mut(id).ok_or("No such playlist")?.name = name;
        Ok(())
    }

    pub fn delete(&mut self, id: u64) {
        self.lists.retain(|l| l.id != id);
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

    pub fn remove(&mut self, id: u64, idx: usize) {
        if let Some(l) = self.get_mut(id) {
            if idx < l.tracks.len() {
                l.tracks.remove(idx);
            }
        }
    }

    pub fn move_up(&mut self, id: u64, idx: usize) {
        if let Some(l) = self.get_mut(id) {
            if idx > 0 && idx < l.tracks.len() {
                l.tracks.swap(idx, idx - 1);
            }
        }
    }

    pub fn move_down(&mut self, id: u64, idx: usize) {
        if let Some(l) = self.get_mut(id) {
            if idx + 1 < l.tracks.len() {
                l.tracks.swap(idx, idx + 1);
            }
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
        let mut ps = Playlists { next_id: u64::MAX, lists: vec![] };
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
}
