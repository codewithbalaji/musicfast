use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::*;
use gpui_kit::*;
use gpui_kit_assets::IconName;

use crate::ACCENT;
use crate::app::PlayerApp;
use crate::store::Repeat;

pub fn mmss(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

fn mode_icon(name: IconName, active: bool) -> Icon {
    Icon::new(name).text_color(if active { rgb(ACCENT) } else { rgb(0x6a6a6a) })
}

pub fn left(app: &PlayerApp, cx: &mut Context<PlayerApp>) -> impl IntoElement {
    let track = app.current_path().and_then(|p| app.track(p));
    let title = match (app.current_path(), track) {
        (None, _) => "No track".to_string(),
        (_, Some(t)) => t.title.clone(),
        (Some(p), None) => p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    };
    let artist = track.map(|t| t.artist.clone()).unwrap_or_default();
    let art = match &app.art {
        Some(a) => div()
            .size(px(170.))
            .child(img(a.clone()).size_full().object_fit(ObjectFit::Cover)),
        None => div()
            .size(px(170.))
            .bg(rgb(0x3a3a3a))
            .flex()
            .items_center()
            .justify_center()
            .child(Icon::new(IconName::Music).size_8()),
    };
    let playing = app.is_playing();
    div()
        .w(px(270.))
        // h_flex centres children; without h_full a window taller than the panel leaves dark strips above and below it.
        .h_full()
        .justify_center()
        .relative()
        .v_flex()
        .gap_3()
        .p_4()
        .items_center()
        .bg(rgb(0x262626))
        .child(
            div()
                .absolute()
                .right_1()
                .top_0()
                .bottom_0()
                .flex()
                .items_center()
                .child(
                    Button::new("collapse")
                        .ghost()
                        .icon(Icon::new(IconName::ChevronsLeft))
                        .on_click(cx.listener(|t, _, _, cx| t.set_left_collapsed(true, cx))),
                ),
        )
        .child(art)
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_2xl()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xffffff))
                .child(title),
        )
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_color(rgb(0xffffff))
                .child(artist),
        )
        .child(
            div()
                .h_flex()
                .gap_3()
                .items_center()
                .child(
                    Button::new("prev")
                        .ghost()
                        .icon(Icon::new(IconName::SkipBack))
                        .on_click(cx.listener(|t, _, w, cx| t.prev(w, cx))),
                )
                .child(
                    Button::new("play")
                        .ghost()
                        .border_2()
                        .border_color(rgb(0xffffff))
                        .w(px(48.))
                        .h(px(48.))
                        .rounded_full()
                        .icon(
                            Icon::new(if playing {
                                IconName::Pause
                            } else {
                                IconName::Play
                            })
                            .text_color(rgb(0xffffff)),
                        )
                        .on_click(cx.listener(|t, _, w, cx| t.toggle_play(w, cx))),
                )
                .child(
                    Button::new("next")
                        .ghost()
                        .icon(Icon::new(IconName::SkipForward))
                        .on_click(cx.listener(|t, _, w, cx| t.next(w, cx))),
                ),
        )
        .child(
            div()
                .h_flex()
                .gap_3()
                .child(
                    Button::new("shuffle")
                        .ghost()
                        .icon(mode_icon(IconName::Shuffle, app.state.shuffle))
                        .on_click(cx.listener(|t, _, _, cx| t.toggle_shuffle(cx))),
                )
                .child(
                    Button::new("repeat")
                        .ghost()
                        .icon(mode_icon(
                            if app.state.repeat == Repeat::One {
                                IconName::Repeat1
                            } else {
                                IconName::Repeat
                            },
                            app.state.repeat != Repeat::Off,
                        ))
                        .on_click(cx.listener(|t, _, _, cx| t.cycle_repeat(cx))),
                ),
        )
        .child(
            div()
                .h_flex()
                .gap_2()
                .items_center()
                .child(Icon::new(IconName::Volume1))
                .child(
                    div()
                        .w(px(130.))
                        .child(crate::ui::bar::bar(&app.volume, false, cx)),
                )
                .child(Icon::new(IconName::Volume2)),
        )
}

pub fn bottom_bar(app: &PlayerApp, cx: &mut Context<PlayerApp>) -> impl IntoElement {
    let total = app.total();
    let known = !total.is_zero();
    div()
        .h_flex()
        .gap_3()
        .items_center()
        .px_4()
        .py_3()
        .bg(rgb(0x262626))
        .children(app.state.left_collapsed.then(|| {
            let play = if app.is_playing() {
                IconName::Pause
            } else {
                IconName::Play
            };
            div()
                .h_flex()
                .child(
                    Button::new("mini-prev")
                        .ghost()
                        .icon(Icon::new(IconName::SkipBack))
                        .on_click(cx.listener(|t, _, w, cx| t.prev(w, cx))),
                )
                .child(
                    Button::new("mini-play")
                        .ghost()
                        .icon(Icon::new(play))
                        .on_click(cx.listener(|t, _, w, cx| t.toggle_play(w, cx))),
                )
                .child(
                    Button::new("mini-next")
                        .ghost()
                        .icon(Icon::new(IconName::SkipForward))
                        .on_click(cx.listener(|t, _, w, cx| t.next(w, cx))),
                )
        }))
        .child(if known { mmss(app.pos) } else { "--:--".into() })
        .child(
            div()
                .flex_1()
                .child(crate::ui::bar::bar(&app.seek, !known, cx)),
        )
        .child(if known { mmss(total) } else { "--:--".into() })
}
