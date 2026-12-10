use std::path::PathBuf;

use serde::{Deserialize, Serialize};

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
