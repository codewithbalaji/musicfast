#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
extern crate gpui_kit as gpui; // gpui-kit macros expect `gpui::` paths

mod app;
mod audio;
mod library;
mod playlists;
mod queue;
mod store;
mod ui;

use gpui_kit::component::*;
use gpui_kit::*;

const ACCENT: u32 = 0xF2DC2E;

fn main() {
    if matches!(std::env::args().nth(1).as_deref(), Some("--version" | "-V")) {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return;
    }
    env_logger::init();

    gpui_kit::application()
        .with_assets(gpui_kit_assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            Theme::update(cx, |t| {
                let accent: Hsla = rgb(ACCENT).into();
                t.primary = accent;
                t.primary_hover = accent.opacity(0.85);
                t.primary_active = accent.opacity(0.7);
                t.primary_foreground = rgb(0x111111).into();
                t.slider_bar = accent;
                t.slider_thumb = accent;
                t.title_bar = rgb(0x2a2a2a).into();
                t.background = rgb(0x1e1e1e).into();
            });
            // Quit when the last window closes (kit's close button) so on_app_quit hooks run.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(660.), px(545.)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("MusicFast".into()),
                    ..TitleBar::title_bar_options()
                }),
                app_id: Some("io.github.codewithbalaji.MusicFast".into()),
                #[cfg(target_os = "linux")]
                window_decorations: Some(WindowDecorations::Client),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| app::PlayerApp::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
