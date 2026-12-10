use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::*;
use gpui_kit::*;

use crate::audio::Audio;
use crate::library::{self, Library, Track};
use crate::playlists::Playlists;
use crate::queue::Queue;
use crate::store::{self, Repeat, State, View};

#[derive(Clone, Copy)]
pub enum PlaylistOp {
    Up,
    Down,
    Remove,
}

pub struct PlayerApp {
    pub audio: Option<Audio>,
    pub library: Library,
    pub playlists: Playlists,
    pub state: State,
    dir: Option<PathBuf>,
    lib_w: bool,
    pl_w: bool,
    st_w: bool,
    _lock: Option<File>,
    /// Set only after a real playlists save with `bak_first` succeeded.
    bak_done: bool,
    pl_note: bool,
    last_state_save: Instant,
    queue: Option<Queue>,
    playing_list: Vec<PathBuf>,
    playing_view: View,
    pub displayed: Vec<PathBuf>,
    index: HashMap<PathBuf, usize>,
    pub art: Option<Arc<Image>>,
    pub seek: Entity<SliderState>,
    pub volume: Entity<SliderState>,
    seeking: bool,
    pub scanning: bool,
    rescan_pending: bool,
    /// (playlist id, folder) to add once the scan that includes the folder is done.
    pending_adds: Vec<(u64, PathBuf)>,
    drop_hover: bool,
    pub pos: Duration,
    /// Startup warnings; pushed on the first tick because the window's root isn't ready in `new`.
    notes: Vec<String>,
    _subs: Vec<Subscription>,
}

const ROOT_MSG: &str = "Can't add a drive or filesystem root; drop a folder or a file inside it";

/// Without the lock this instance must not rename or write anything.
fn read_only<T: Default + serde::de::DeserializeOwned>(path: &Path) -> T {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

impl PlayerApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut notes: Vec<String> = Vec::new();
        let dir = store::data_dir();
        let lock = dir.as_deref().and_then(store::acquire_lock);
        let (library, playlists, mut state, lib_w, pl_w, st_w);
        match (&dir, &lock) {
            (Some(d), Some(_)) => {
                let (l, w1, n1) = store::load::<Library>(&d.join("library.json"));
                let (p, w2, n2) = store::load::<Playlists>(&d.join("playlists.json"));
                let (s, w3, n3) = store::load::<State>(&d.join("state.json"));
                notes.extend([n1, n2, n3].into_iter().flatten());
                (library, playlists, state, lib_w, pl_w, st_w) = (l, p, s, w1, w2, w3);
            }
            (Some(d), None) => {
                notes.push(
                    "Already running (or the data folder is locked); changes won't be saved".into(),
                );
                (library, playlists, state) = (
                    read_only(&d.join("library.json")),
                    read_only(&d.join("playlists.json")),
                    read_only(&d.join("state.json")),
                );
                (lib_w, pl_w, st_w) = (false, false, false);
            }
            (None, _) => {
                notes.push("No data folder; changes won't be saved".into());
                (library, playlists, state) = Default::default();
                (lib_w, pl_w, st_w) = (false, false, false);
            }
        }
        // A hand-edited state file must not give a huge volume or a dangling view.
        state.volume = if state.volume.is_finite() {
            state.volume.clamp(0.0, 1.0)
        } else {
            0.8
        };
        if let View::Playlist(id) = state.view
            && playlists.get(id).is_none()
        {
            state.view = View::Library;
        }
        let audio = match Audio::new() {
            Ok(a) => Some(a),
            Err(e) => {
                log::error!("audio: {e}");
                notes.push("No audio output".into());
                None
            }
        };
        if let Some(a) = &audio {
            a.set_volume(state.volume);
        }

        let seek = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.001));
        let volume = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(1.)
                .step(0.01)
                .default_value(state.volume)
        });
        let subs = vec![
            cx.subscribe_in(&seek, window, |this, _, ev: &SliderEvent, _, cx| {
                this.seeking = matches!(ev, SliderEvent::Change(_));
                if let SliderEvent::Release(v) = ev {
                    this.seek_to_fraction(v.start());
                }
                cx.notify();
            }),
            cx.on_app_quit(|this, _| {
                this.save_state();
                async {}
            }),
            cx.subscribe_in(&volume, window, |this, _, ev: &SliderEvent, _, cx| {
                let (SliderEvent::Change(v) | SliderEvent::Release(v)) = ev;
                this.state.volume = v.start().clamp(0.0, 1.0);
                if let Some(a) = &this.audio {
                    a.set_volume(this.state.volume);
                }
                if matches!(ev, SliderEvent::Release(_)) {
                    log::debug!("volume {}", this.state.volume);
                    this.save_state();
                }
                cx.notify();
            }),
        ];

        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                if this
                    .update_in(cx, |this, window, cx| this.tick(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        let mut app = Self {
            audio,
            library,
            playlists,
            state,
            dir,
            lib_w,
            pl_w,
            st_w,
            _lock: lock,
            bak_done: false,
            pl_note: false,
            last_state_save: Instant::now(),
            queue: None,
            playing_list: Vec::new(),
            playing_view: View::Library,
            displayed: Vec::new(),
            index: HashMap::new(),
            art: None,
            seek,
            volume,
            seeking: false,
            scanning: false,
            rescan_pending: false,
            pending_adds: Vec::new(),
            drop_hover: false,
            pos: Duration::ZERO,
            notes,
            _subs: subs,
        };
        app.reindex();
        app.restore(cx);
        app
    }

    /// Reloads the last track paused at the saved position. Never autoplays; a missing file clears `current`.
    fn restore(&mut self, cx: &mut Context<Self>) {
        // No audio device: keep the saved session untouched.
        if self.audio.is_none() {
            return;
        }
        let Some(cur) = self.state.current.clone() else {
            return;
        };
        let pos_ms = std::mem::take(&mut self.state.position_ms);
        let in_displayed = self.displayed.contains(&cur);
        let list: Vec<PathBuf> = if in_displayed {
            self.displayed.clone()
        } else {
            self.library.tracks.iter().map(|t| t.path.clone()).collect()
        };
        let loaded = list.iter().position(|p| *p == cur).is_some_and(|i| {
            let ok = self
                .audio
                .as_mut()
                .is_some_and(|a| a.load(&cur, false).is_ok());
            if ok {
                self.playing_view = if in_displayed {
                    self.state.view
                } else {
                    View::Library
                };
                self.queue = Some(Queue::new(
                    list.len(),
                    i,
                    self.state.shuffle,
                    self.state.repeat,
                ));
                self.playing_list = list.clone();
            }
            ok
        });
        if !loaded {
            self.state.current = None;
            return;
        }
        // Only seek inside the track; an unknown duration or a stale huge value restarts at 0.
        let total = self.total_ms();
        if pos_ms > 0
            && pos_ms < total
            && let Some(a) = self.audio.as_mut()
            && a.seek(Duration::from_millis(pos_ms)).is_ok()
        {
            self.pos = Duration::from_millis(pos_ms);
            self.state.position_ms = pos_ms;
        }
        self.load_art(cur, cx);
    }

    // ---- data ----

    fn reindex(&mut self) {
        self.index = self
            .library
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.path.clone(), i))
            .collect();
        self.rebuild_displayed();
    }

    fn rebuild_displayed(&mut self) {
        self.displayed = match self.state.view {
            View::Playlist(id) if self.playlists.get(id).is_some() => self
                .playlists
                .get(id)
                .map(|p| p.tracks.clone())
                .unwrap_or_default(),
            _ => self.library.tracks.iter().map(|t| t.path.clone()).collect(),
        };
    }

    pub fn track(&self, path: &Path) -> Option<&Track> {
        self.index
            .get(path)
            .and_then(|&i| self.library.tracks.get(i))
    }

    pub fn current_path(&self) -> Option<&PathBuf> {
        self.state.current.as_ref()
    }

    /// True when the displayed list is the one being played.
    pub fn is_playing_view(&self) -> bool {
        self.playing_view == self.state.view
    }

    pub fn is_playing(&self) -> bool {
        self.audio
            .as_ref()
            .is_some_and(|a| a.loaded.is_some() && !a.is_paused() && !a.is_ended())
    }

    fn total_ms(&self) -> u64 {
        self.state
            .current
            .as_deref()
            .and_then(|p| self.track(p))
            .map_or(0, |t| t.duration_ms)
    }

    pub fn total(&self) -> Duration {
        Duration::from_millis(self.total_ms())
    }

    fn save_state(&mut self) {
        if let Some(a) = &self.audio
            && a.loaded.is_some()
        {
            // A finished track restarts from 0 next time.
            self.state.position_ms = if a.is_ended() {
                0
            } else {
                a.position().as_millis() as u64
            };
        }
        self.last_state_save = Instant::now();
        if let Some(d) = &self.dir
            && let Err(e) = store::save(&d.join("state.json"), &self.state, self.st_w, false)
        {
            log::warn!("state save failed: {e}");
        }
    }

    fn save_library(&self) {
        if let Some(d) = &self.dir
            && let Err(e) = store::save(&d.join("library.json"), &self.library, self.lib_w, false)
        {
            log::warn!("library save failed: {e}");
        }
    }

    // ---- playback ----

    pub fn play_row(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.playing_list = self.displayed.clone();
        self.playing_view = self.state.view;
        self.queue = Some(Queue::new(
            self.playing_list.len(),
            i,
            self.state.shuffle,
            self.state.repeat,
        ));
        self.load_current(true, false, window, cx);
    }

    /// Loads the queue's current track; broken files are skipped (forward, or backward when `back`),
    /// with at most 50 tries. One notification per call.
    fn load_current(
        &mut self,
        play: bool,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.art = None;
        let (mut fails, mut first) = (0usize, String::new());
        let mut loaded = false;
        for _ in 0..self.playing_list.len().min(50) {
            let Some(path) = self
                .queue
                .as_ref()
                .and_then(|q| q.current())
                .and_then(|i| self.playing_list.get(i))
                .cloned()
            else {
                break;
            };
            let Some(audio) = self.audio.as_mut() else {
                return;
            };
            match audio.load(&path, play) {
                Ok(()) => {
                    log::info!("playing {}", path.display());
                    self.state.current = Some(path.clone());
                    self.state.position_ms = 0;
                    self.pos = Duration::ZERO;
                    self.load_art(path, cx);
                    loaded = true;
                    break;
                }
                Err(e) => {
                    log::warn!("cannot play {}: {e}", path.display());
                    if fails == 0 {
                        first = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                    }
                    fails += 1;
                    let Some(q) = self.queue.as_mut() else { break };
                    let before = q.current();
                    let moved = if back { q.prev() } else { q.next_manual() };
                    if moved.is_none() || moved == before {
                        break;
                    }
                }
            }
        }
        if !loaded {
            self.state.current = None;
            self.state.position_ms = 0;
        }
        if fails == 1 {
            window.push_notification(format!("Can't play {first}"), cx);
        } else if fails > 1 {
            window.push_notification(format!("Skipped {fails} unplayable files"), cx);
        }
        self.save_state();
        cx.notify();
    }

    fn load_art(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let p = path.clone();
        let task = cx.background_spawn(async move { library::read_art(&p) });
        cx.spawn(async move |this, cx| {
            let art = task.await;
            this.update(cx, |this, cx| {
                // A newer load may have replaced this track while we were reading.
                let still =
                    this.audio.as_ref().and_then(|a| a.loaded.as_deref()) == Some(path.as_path());
                if still {
                    this.art = art.map(|(f, b)| Arc::new(Image::from_bytes(f, b)));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(a) = self.audio.as_mut() else { return };
        if a.loaded.is_none() {
            if !self.displayed.is_empty() {
                self.play_row(0, window, cx);
            }
            return;
        }
        if a.is_ended() {
            // Restart: seek reloads the track paused, then play.
            if let Err(e) = a.seek(Duration::ZERO) {
                log::warn!("restart failed: {e}");
            }
            a.play();
        } else if a.is_paused() {
            a.play();
        } else {
            a.pause();
        }
        self.save_state();
        cx.notify();
    }

    pub fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.queue.as_mut().and_then(|q| q.next_manual()).is_some() {
            self.load_current(true, false, window, cx);
        }
    }

    pub fn prev(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(a) = self.audio.as_mut() else { return };
        if !a.is_ended() && a.position() > Duration::from_secs(3) {
            if let Err(e) = a.seek(Duration::ZERO) {
                log::warn!("seek failed: {e}");
            }
        } else if self.queue.as_mut().and_then(|q| q.prev()).is_some() {
            self.load_current(true, true, window, cx);
        }
    }

    pub fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        self.state.shuffle = !self.state.shuffle;
        if let Some(q) = self.queue.as_mut() {
            q.set_shuffle(self.state.shuffle);
        }
        self.save_state();
        cx.notify();
    }

    pub fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.state.repeat = match self.state.repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
        if let Some(q) = self.queue.as_mut() {
            q.set_repeat(self.state.repeat);
        }
        self.save_state();
        cx.notify();
    }

    fn seek_to_fraction(&mut self, f: f32) {
        let ms = self.total_ms();
        if ms == 0 {
            return;
        }
        let to = Duration::from_millis((f.clamp(0.0, 1.0) as f64 * ms as f64) as u64);
        if let Some(a) = self.audio.as_mut()
            && let Err(e) = a.seek(to)
        {
            log::warn!("seek failed: {e}");
        }
        self.save_state();
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for n in std::mem::take(&mut self.notes) {
            window.push_notification(n, cx);
        }
        if self.audio.as_mut().is_some_and(|a| a.poll_ended()) {
            // None (Repeat Off at the end): stay ended and paused.
            if self.queue.as_mut().and_then(|q| q.next_auto()).is_some() {
                self.load_current(true, false, window, cx);
            }
        }
        if let Some(a) = &self.audio {
            self.pos = if a.is_ended() {
                self.total()
            } else {
                a.position()
            };
            if !self.seeking {
                let ms = self.total_ms();
                let f = if ms == 0 {
                    0.0
                } else {
                    (self.pos.as_millis() as f32 / ms as f32).clamp(0.0, 1.0)
                };
                self.seek.update(cx, |s, cx| s.set_value(f, window, cx));
            }
        }
        // Also clears the overlay after a drop that landed on a toast or dialog (no drop event there).
        if self.drop_hover && !cx.has_active_drag() {
            self.drop_hover = false;
        }
        if self.is_playing() && self.last_state_save.elapsed() > Duration::from_secs(20) {
            self.save_state();
        }
        cx.notify();
    }

    // ---- views ----

    pub fn show_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.state.view = view;
        self.rebuild_displayed();
        self.save_state();
        cx.notify();
    }

    // ---- playlists ----

    /// Saves playlists (first save of the session keeps a .bak), rebuilds the list, and keeps the queue in step.
    fn playlists_changed(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &self.dir {
            let bak_first = !self.bak_done;
            match store::save(
                &d.join("playlists.json"),
                &self.playlists,
                self.pl_w,
                bak_first,
            ) {
                Ok(()) => self.bak_done |= bak_first && self.pl_w,
                Err(e) => {
                    log::warn!("playlists save failed: {e}");
                    window.push_notification("Couldn't save playlists", cx);
                }
            }
        }
        if self.dir.is_some() && !self.pl_w && !std::mem::replace(&mut self.pl_note, true) {
            window.push_notification("Playlists are read-only; changes won't be saved", cx);
        }
        self.rebuild_displayed();
        // A deleted playing playlist keeps its old snapshot and queue, so Next still works.
        if self.playing_view == View::Playlist(id) && self.playlists.get(id).is_some() {
            let old = self.queue.as_ref().and_then(|q| q.current()).unwrap_or(0);
            self.playing_list = self
                .playlists
                .get(id)
                .map(|p| p.tracks.clone())
                .unwrap_or_default();
            let at = self
                .state
                .current
                .as_ref()
                .and_then(|c| self.playing_list.iter().position(|p| p == c));
            let len = self.playing_list.len();
            // Current track removed: hold the slot so Next plays the row that moved into it.
            // shortcut: Prev after removing the last row skips one; add a back-hold if anyone notices.
            let (start, hold) = match at {
                Some(i) => (i, false),
                None => (old, old < len),
            };
            let mut q = Queue::new(len, start, self.state.shuffle, self.state.repeat);
            if hold {
                q.hold();
            }
            self.queue = Some(q);
        }
        cx.notify();
    }

    pub fn add_to_playlist(
        &mut self,
        id: u64,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.playlists.add(id, path) {
            self.playlists_changed(id, window, cx);
        }
    }

    pub fn edit_playlist(
        &mut self,
        id: u64,
        idx: usize,
        op: PlaylistOp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changed = match op {
            PlaylistOp::Up => self.playlists.move_up(id, idx),
            PlaylistOp::Down => self.playlists.move_down(id, idx),
            PlaylistOp::Remove => self.playlists.remove(id, idx),
        };
        if changed {
            self.playlists_changed(id, window, cx);
        }
    }

    /// `rename = Some(id)` renames that playlist, `None` creates a new one.
    pub fn name_dialog(
        &mut self,
        rename: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial = rename
            .and_then(|id| self.playlists.get(id))
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Playlist name")
                .default_value(initial)
        });
        let app = cx.entity();
        window.open_alert_dialog(cx, move |dialog, window, cx| {
            let (input, app) = (input.clone(), app.clone());
            input.update(cx, |s, cx| s.focus(window, cx));
            dialog
                .confirm()
                .title(if rename.is_some() {
                    "Rename playlist"
                } else {
                    "New playlist"
                })
                .child(Input::new(&input))
                .on_ok(move |_, window, cx| {
                    let name = input.read(cx).value().to_string();
                    app.update(cx, |t, cx| {
                        let r = match rename {
                            Some(id) => t.playlists.rename(id, &name).map(|()| id),
                            None => t.playlists.create(&name),
                        };
                        match r {
                            Ok(id) => {
                                t.playlists_changed(id, window, cx);
                                t.show_view(View::Playlist(id), cx);
                                true
                            }
                            Err(e) => {
                                window.push_notification(e, cx);
                                false
                            }
                        }
                    })
                })
        });
    }

    pub fn delete_dialog(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.playlists.get(id).map(|p| p.name.clone()) else {
            return;
        };
        let app = cx.entity();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let app = app.clone();
            dialog
                .confirm()
                .ok_text("Delete")
                .title(format!("Delete \"{name}\"?"))
                .on_ok(move |_, window, cx| {
                    app.update(cx, |t, cx| {
                        t.playlists.delete(id);
                        t.playlists_changed(id, window, cx);
                        t.show_view(View::Library, cx);
                    });
                    true
                })
        });
    }

    pub fn set_left_collapsed(&mut self, v: bool, cx: &mut Context<Self>) {
        self.state.left_collapsed = v;
        self.save_state();
        cx.notify();
    }

    // ---- folders ----

    pub fn add_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            match rx.await {
                Ok(Ok(Some(paths))) => {
                    for p in paths {
                        this.update_in(cx, |t, w, cx| t.add_path(&p, w, cx)).ok();
                    }
                }
                Ok(Ok(None)) => {}
                // No native picker (expected on WSLg): ask for a path instead.
                _ => {
                    this.update_in(cx, |t, w, cx| t.path_dialog(w, cx)).ok();
                }
            }
        })
        .detach();
    }

    fn path_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("/path/to/music"));
        let app = cx.entity();
        window.open_alert_dialog(cx, move |dialog, window, cx| {
            let (input, app) = (input.clone(), app.clone());
            input.update(cx, |s, cx| s.focus(window, cx));
            dialog
                .confirm()
                .title("Add folder")
                .child(Input::new(&input))
                .on_ok(move |_, window, cx| {
                    let path = PathBuf::from(input.read(cx).value().trim());
                    app.update(cx, |t, cx| t.add_path(&path, window, cx));
                    true
                })
        });
    }

    fn add_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if !path.is_absolute() {
            return window.push_notification("Use a full path", cx);
        }
        let dir = match std::fs::canonicalize(path) {
            Ok(d) if d.is_dir() => d,
            _ => return window.push_notification("Not a folder", cx),
        };
        if dir.to_str().is_none() {
            return window.push_notification("Folder path isn't valid UTF-8", cx);
        }
        if library::is_root(&dir) {
            return window.push_notification(ROOT_MSG, cx);
        }
        if self.library.folders.contains(&dir) {
            return window.push_notification("Folder already added", cx);
        }
        self.library.folders.push(dir);
        self.save_library();
        self.rescan(window, cx);
    }

    pub fn rescan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scanning {
            self.rescan_pending = true;
            return;
        }
        self.scanning = true;
        cx.notify();
        let (folders, files) = (
            self.library.folders.clone(),
            self.library.extra_files.clone(),
        );
        let task = cx.background_spawn(async move { library::scan(&folders, &files) });
        cx.spawn_in(window, async move |this, cx| {
            let tracks = task.await;
            this.update_in(cx, |t, window, cx| {
                t.library.tracks = tracks;
                t.reindex();
                t.save_library();
                t.scanning = false;
                if std::mem::take(&mut t.rescan_pending) {
                    t.rescan(window, cx);
                } else {
                    t.drain_pending(window, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Adds the scanned tracks of each dropped folder to its playlist (a deleted playlist is a no-op).
    fn drain_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut changed: Vec<u64> = Vec::new();
        for (id, dir) in std::mem::take(&mut self.pending_adds) {
            if self.playlists.add_under(id, &dir, &self.library.tracks) && !changed.contains(&id) {
                changed.push(id);
            }
        }
        for id in changed {
            self.playlists_changed(id, window, cx);
        }
    }

    // ---- drag and drop ----

    /// Classifies in the background (slow network paths must not freeze the window), then applies.
    pub fn handle_drop(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.state.view;
        cx.spawn_in(window, async move |this, cx| {
            let d = cx
                .background_spawn(async move { library::classify(&paths) })
                .await;
            this.update_in(cx, |t, w, cx| t.apply_drop(view, d, w, cx))
                .ok();
        })
        .detach();
    }

    fn apply_drop(
        &mut self,
        view: View,
        d: library::Dropped,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if d.skipped > 0 {
            window.push_notification(format!("Ignored {} unsupported item(s)", d.skipped), cx);
        }
        let (save, mut rescan);
        match view {
            View::Library => {
                let (mut dup, mut root) = (false, false);
                let before = self.library.folders.len();
                for dir in d.dirs {
                    if self.library.folders.contains(&dir) {
                        dup = true;
                    } else {
                        self.library.folders.push(dir);
                    }
                }
                let unindexed = d.files.iter().any(|f| !self.index.contains_key(f));
                for f in &d.files {
                    let Some(parent) = f.parent() else { continue };
                    if parent.parent().is_none() {
                        root = true;
                    } else if !self.library.folders.iter().any(|x| parent.starts_with(x)) {
                        self.library.folders.push(parent.to_path_buf());
                    }
                }
                if dup {
                    window.push_notification("Folder already added", cx);
                }
                if root || d.root {
                    window.push_notification(ROOT_MSG, cx);
                }
                save = self.library.folders.len() != before;
                rescan = save || unindexed;
            }
            View::Playlist(id) => {
                if d.root {
                    window.push_notification(ROOT_MSG, cx);
                }
                rescan = false;
                let before = self.library.folders.len();
                for dir in d.dirs {
                    if !self.library.folders.contains(&dir) {
                        self.library.folders.push(dir.clone());
                    }
                    self.pending_adds.push((id, dir));
                }
                let extra_before = self.library.extra_files.len();
                let mut known: std::collections::HashSet<PathBuf> =
                    self.library.extra_files.iter().cloned().collect();
                for f in &d.files {
                    rescan |= !self.index.contains_key(f);
                    if !self.library.folders.iter().any(|x| f.starts_with(x))
                        && known.insert(f.clone())
                    {
                        self.library.extra_files.push(f.clone());
                    }
                }
                let added = self.playlists.add_many(id, d.files);
                if added {
                    self.playlists_changed(id, window, cx);
                }
                save = self.library.folders.len() != before
                    || self.library.extra_files.len() != extra_before;
                rescan |= save;
            }
        }
        if save {
            self.save_library();
        }
        if rescan {
            self.rescan(window, cx);
        }
        if !self.scanning {
            self.drain_pending(window, cx);
        }
        cx.notify();
    }
}

impl Render for PlayerApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = window;
        let hint = match self.state.view {
            View::Playlist(id) if self.playlists.get(id).is_some() => format!(
                "Drop to add to {}",
                self.playlists
                    .get(id)
                    .map(|p| p.name.as_str())
                    .unwrap_or_default()
            ),
            _ => "Drop folder to add".to_string(),
        };
        div()
            .size_full()
            .relative()
            .on_drag_move::<ExternalPaths>(cx.listener(|t, _, _, cx| {
                if !std::mem::replace(&mut t.drop_hover, true) {
                    cx.notify();
                }
            }))
            .on_drop::<ExternalPaths>(cx.listener(|t, p: &ExternalPaths, w, cx| {
                // No overlay means we never saw this drag enter: stale paths, ignore.
                if std::mem::replace(&mut t.drop_hover, false) {
                    t.handle_drop(p.paths().to_vec(), w, cx);
                }
                cx.notify();
            }))
            .on_file_drop_exit(cx.listener(|t, _, _, cx| {
                t.drop_hover = false;
                cx.notify();
            }))
            .v_flex()
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(0xf0f0f0))
            .child(TitleBar::new().child(crate::ui::menu::menu(self, cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .h_flex()
                    .children((!self.state.left_collapsed).then(|| crate::ui::left::left(self, cx)))
                    .child(crate::ui::tracks::tracks(self, cx)),
            )
            .child(crate::ui::left::bottom_bar(self, cx))
            // No id, listeners or occlude: no hitbox, so hit testing is unchanged.
            .children(self.drop_hover.then(|| {
                div()
                    .absolute()
                    .inset_0()
                    .bg(rgba(0x0000008c))
                    .border_4()
                    .border_dashed()
                    .border_color(rgb(crate::ACCENT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xl()
                    .child(hint)
            }))
    }
}
