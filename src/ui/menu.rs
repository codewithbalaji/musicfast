use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::*;

use crate::app::PlayerApp;
use crate::store::View;

pub fn menu(app: &PlayerApp, cx: &mut Context<PlayerApp>) -> impl IntoElement {
    let entity = cx.entity();
    let view = app.state.view;
    let lists: Vec<(u64, String)> = app
        .playlists
        .lists
        .iter()
        .map(|l| (l.id, l.name.clone()))
        .collect();
    Button::new("menu")
        .ghost()
        .label("Menu")
        .dropdown_menu(move |mut menu, _, _| {
            let e = entity.clone();
            menu = menu.item(
                PopupMenuItem::new("Library")
                    .checked(view == View::Library)
                    .on_click(move |_, _, cx| e.update(cx, |t, cx| t.show_view(View::Library, cx))),
            );
            for (id, name) in &lists {
                let (e, id) = (entity.clone(), *id);
                menu = menu.item(
                    PopupMenuItem::new(name.clone())
                        .checked(view == View::Playlist(id))
                        .on_click(move |_, _, cx| {
                            e.update(cx, |t, cx| t.show_view(View::Playlist(id), cx))
                        }),
                );
            }
            let cur = match view {
                View::Playlist(id) => Some(id),
                View::Library => None,
            };
            let (n, r, d, a, s) = (
                entity.clone(),
                entity.clone(),
                entity.clone(),
                entity.clone(),
                entity.clone(),
            );
            let menu = menu
                .separator()
                .item(
                    PopupMenuItem::new("New playlist…")
                        .on_click(move |_, w, cx| n.update(cx, |t, cx| t.name_dialog(None, w, cx))),
                )
                .item(
                    PopupMenuItem::new("Rename playlist…")
                        .disabled(cur.is_none())
                        .on_click(move |_, w, cx| {
                            if let Some(id) = cur {
                                r.update(cx, |t, cx| t.name_dialog(Some(id), w, cx))
                            }
                        }),
                )
                .item(
                    PopupMenuItem::new("Delete playlist…")
                        .disabled(cur.is_none())
                        .on_click(move |_, w, cx| {
                            if let Some(id) = cur {
                                d.update(cx, |t, cx| t.delete_dialog(id, w, cx))
                            }
                        }),
                )
                .separator()
                .item(
                    PopupMenuItem::new("Add folder…")
                        .on_click(move |_, w, cx| a.update(cx, |t, cx| t.add_folder(w, cx))),
                )
                .item(
                    PopupMenuItem::new("Rescan library")
                        .on_click(move |_, w, cx| s.update(cx, |t, cx| t.rescan(w, cx))),
                );
            #[cfg(all(debug_assertions, feature = "driver"))]
            let menu = {
                let e = entity.clone();
                menu.item(
                    PopupMenuItem::new("Debug: drop paths").on_click(move |_, w, cx| {
                        let paths = std::env::split_paths(
                            &std::env::var_os("MP_DEBUG_DROP").unwrap_or_default(),
                        )
                        .collect();
                        e.update(cx, |t, cx| t.handle_drop(paths, w, cx))
                    }),
                )
            };
            menu
        })
}
