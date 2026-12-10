use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::*;

use crate::app::PlayerApp;

pub fn menu(cx: &mut Context<PlayerApp>) -> impl IntoElement {
    let app = cx.entity();
    Button::new("menu").ghost().label("Menu").dropdown_menu(move |menu, _, _| {
        let (a, b, c) = (app.clone(), app.clone(), app.clone());
        menu.item(PopupMenuItem::new("Library").on_click(move |_, _, cx| a.update(cx, |t, cx| t.show_library(cx))))
            .item(PopupMenuItem::new("Add folder…").on_click(move |_, w, cx| b.update(cx, |t, cx| t.add_folder(w, cx))))
            .item(PopupMenuItem::new("Rescan library").on_click(move |_, _, cx| c.update(cx, |t, cx| t.rescan(cx))))
    })
}
