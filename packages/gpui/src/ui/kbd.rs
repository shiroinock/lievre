//! Kbd (`.lv-kbd` in lievre.css): a key in the key guide (`⌃-`, `Esc`, `j`).
use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

use super::{ActiveTheme, hsla, mono};
use crate::tokens::{radius, space, text, weight};

/// `.lv-kbd`: min-width 20px, height 20px, padding 0 4px.
pub const HEIGHT: f32 = 20.0;

/// One key, drawn as a key cap. The text is read as it is, so write the key's name (`Esc`).
#[derive(IntoElement)]
pub struct Kbd {
    key: SharedString,
}

impl Kbd {
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self { key: key.into() }
    }
}

impl RenderOnce for Kbd {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        // font: var(--lv-text-mono-min) / 1 var(--lv-font-mono), centred in the 18px inside.
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(HEIGHT))
            .h(px(HEIGHT))
            .px(px(space::S1))
            .border_1()
            .border_color(hsla(p.border))
            .rounded(px(radius::SM))
            .bg(hsla(p.surface_raised))
            .text_color(hsla(p.muted))
            .font(mono(weight::REGULAR))
            .text_size(px(text::MONO_MIN))
            .line_height(px(HEIGHT - 2.0))
            .whitespace_nowrap()
            .child(self.key)
    }
}
