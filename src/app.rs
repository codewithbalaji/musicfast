use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::*;
use gpui_kit_assets::IconName;

pub struct App {
    left_collapsed: bool,
}

impl App {
    pub fn new() -> Self {
        Self { left_collapsed: false }
    }
}

impl Render for App {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let left = (!self.left_collapsed).then(|| {
            div()
                .w(px(270.))
                .v_flex()
                .gap_3()
                .p_4()
                .items_center()
                .bg(rgb(0x262626))
                .child(
                    div().w_full().h_flex().justify_end().child(
                        Button::new("collapse").ghost().icon(Icon::new(IconName::ChevronsLeft)).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.left_collapsed = true;
                                cx.notify();
                            }),
                        ),
                    ),
                )
                .child(
                    div()
                        .size(px(170.))
                        .bg(rgb(0x3a3a3a))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::Music).size_8()),
                )
                .child(div().text_2xl().font_weight(FontWeight::BOLD).child("No track"))
                .child(
                    div()
                        .h_flex()
                        .gap_3()
                        .child(Button::new("prev").ghost().icon(Icon::new(IconName::SkipBack)))
                        .child(Button::new("play").primary().icon(Icon::new(IconName::Play)))
                        .child(Button::new("next").ghost().icon(Icon::new(IconName::SkipForward))),
                )
                .child(
                    div()
                        .h_flex()
                        .gap_3()
                        .child(Button::new("shuffle").ghost().icon(Icon::new(IconName::Shuffle)))
                        .child(Button::new("repeat").ghost().icon(Icon::new(IconName::Repeat))),
                )
        });
        let expand = self.left_collapsed.then(|| {
            Button::new("expand").ghost().icon(Icon::new(IconName::ChevronsRight)).on_click(cx.listener(
                |this, _, _, cx| {
                    this.left_collapsed = false;
                    cx.notify();
                },
            ))
        });

        div()
            .size_full()
            .v_flex()
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(0xf0f0f0))
            .child(TitleBar::new().child(
                Button::new("menu").ghost().label("Menu").dropdown_menu(|menu, _, _| {
                    menu.item(PopupMenuItem::new("Add folder…").on_click(|_, _, _| log::info!("add folder")))
                }),
            ))
            .child(
                div()
                    .flex_1()
                    .h_flex()
                    .children(left)
                    .child(div().flex_1().v_flex().p_2().children(expand).child("Track list placeholder")),
            )
            .child(
                div()
                    .h_flex()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .bg(rgb(0x262626))
                    .child("0:00")
                    .child(div().flex_1().h(px(4.)).bg(rgb(0x444444)))
                    .child("0:00"),
            )
    }
}
