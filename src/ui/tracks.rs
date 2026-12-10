use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_kit_assets::IconName;

use super::left::mmss;
use crate::ACCENT;
use crate::app::{PlayerApp, PlaylistOp};
use crate::store::View;

pub fn tracks(app: &PlayerApp, cx: &mut Context<PlayerApp>) -> impl IntoElement {
    let expand = app.state.left_collapsed.then(|| {
        Button::new("expand")
            .ghost()
            .icon(Icon::new(IconName::ChevronsRight))
            .on_click(cx.listener(|t, _, _, cx| t.set_left_collapsed(false, cx)))
    });
    let empty = match app.state.view {
        View::Library => "No music yet. Menu → Add folder…",
        View::Playlist(_) => "Empty playlist. Right-click tracks in Library to add.",
    };
    let body = if app.displayed.is_empty() {
        div()
            .p_4()
            .text_color(rgb(0x9a9a9a))
            .child(empty)
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_h_0()
            .child(uniform_list("tracks", app.displayed.len(), cx.processor(rows)).size_full())
            .into_any_element()
    };
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .v_flex()
        .children((app.scanning || app.state.left_collapsed).then(|| {
            div()
                .h_flex()
                .px_2()
                .h(px(32.))
                .items_center()
                .children(expand)
                .child(div().text_color(rgb(0x9a9a9a)).child(if app.scanning {
                    "Scanning…"
                } else {
                    ""
                }))
        }))
        .child(body)
}

fn rows(
    app: &mut PlayerApp,
    range: Range<usize>,
    _: &mut Window,
    cx: &mut Context<PlayerApp>,
) -> Vec<AnyElement> {
    range
        .map(|i| {
            let path = &app.displayed[i];
            let t = app.track(path);
            let title = t.map(|t| t.title.clone()).unwrap_or_else(|| {
                path.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
            let dur = t.map_or("--:--".to_string(), |t| {
                if t.duration_ms == 0 {
                    "--:--".into()
                } else {
                    mmss(std::time::Duration::from_millis(t.duration_ms))
                }
            });
            let (entity, view, path, len) = (
                cx.entity(),
                app.state.view,
                path.clone(),
                app.displayed.len(),
            );
            let lists: Vec<(u64, String)> = app
                .playlists
                .lists
                .iter()
                .map(|l| (l.id, l.name.clone()))
                .collect();
            let on = app.is_playing_view() && app.current_path() == Some(&path);
            div()
                .id(("row", i))
                .w_full()
                .h(px(56.))
                .text_lg()
                .px_4()
                .h_flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(rgb(0x2e2e2e))
                .when(on, |d| d.bg(rgb(ACCENT)).text_color(rgb(0x111111)))
                .on_click(cx.listener(move |t, _, w, cx| t.play_row(i, w, cx)))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .child(format!("{:02}. {title}", i + 1)),
                )
                .child(dur)
                .context_menu(move |menu, window, cx| match view {
                    View::Library => {
                        let (entity, path, lists) = (entity.clone(), path.clone(), lists.clone());
                        menu.submenu("Add to playlist", window, cx, move |mut sub, _, _| {
                            if lists.is_empty() {
                                return sub
                                    .item(PopupMenuItem::new("No playlists yet").disabled(true));
                            }
                            for (id, name) in &lists {
                                let (e, p, id) = (entity.clone(), path.clone(), *id);
                                sub = sub.item(PopupMenuItem::new(name.clone()).on_click(
                                    move |_, w, cx| {
                                        let p = p.clone();
                                        e.update(cx, |t, cx| t.add_to_playlist(id, p, w, cx))
                                    },
                                ));
                            }
                            sub
                        })
                    }
                    View::Playlist(id) => {
                        let item = |label: &'static str, op: PlaylistOp, off: bool| {
                            let e = entity.clone();
                            PopupMenuItem::new(label)
                                .disabled(off)
                                .on_click(move |_, w, cx| {
                                    e.update(cx, |t, cx| t.edit_playlist(id, i, op, w, cx))
                                })
                        };
                        menu.item(item("Move up", PlaylistOp::Up, i == 0))
                            .item(item("Move down", PlaylistOp::Down, i + 1 == len))
                            .item(item("Remove from playlist", PlaylistOp::Remove, false))
                    }
                })
                .into_any_element()
        })
        .collect()
}
