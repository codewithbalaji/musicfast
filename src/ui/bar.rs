use gpui_kit::base::{Slider, SliderIndicator, SliderTrack};
use gpui_kit::component::slider::SliderState;
use gpui_kit::gpui::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::ACCENT;

/// Mockup-style slider: dark track, yellow fill, no knob. The 24 px track is the hit area.
pub fn bar(state: &Entity<SliderState>, disabled: bool, cx: &App) -> impl IntoElement {
    let fill = div()
        .absolute()
        .left_0()
        .top_0()
        .h_full()
        .w(relative(state.read(cx).percentage().end))
        .rounded_full()
        .bg(rgb(ACCENT))
        .when(disabled, |d| d.opacity(0.5));
    Slider::new(state).disabled(disabled).w_full().child(
        SliderTrack::new(state)
            .disabled(disabled)
            .h_6()
            .w_full()
            .flex()
            .items_center()
            .child(
                SliderIndicator::new(state)
                    .relative()
                    .w_full()
                    .h_1p5()
                    .rounded_full()
                    .bg(rgb(0x0a0a0a))
                    .child(fill),
            ),
    )
}
