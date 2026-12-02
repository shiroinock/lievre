//! 短い知らせを表示する帯。
use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::button::{Badge, Button, Size, Variant};
use super::{ActiveTheme, hsla, sans};
use crate::core::{color::Color, line};
use crate::tokens::{Palette, space, text, weight};

pub use super::button::Tone;

/// 32px の Button(Size::Sm)が上下 4px ずつ余白を残して収まる高さ。
const HEIGHT: f32 = 40.0;

/** 短い印と補足を一行で表示し、右端に操作を一つ置ける帯。 */
#[derive(IntoElement)]
pub struct Banner {
    id: ElementId,
    label: SharedString,
    text: SharedString,
    tone: Tone,
    action: Option<Button>,
}

impl Banner {
    /** 帯を識別する ID と、左端に表示する短い印を指定する。 */
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            text: SharedString::default(),
            tone: Tone::Neutral,
            action: None,
        }
    }

    /** 印の右に置く短い補足。改行は空白にし、幅が足りないときは末尾を省略する。 */
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.text = if text.contains(['\r', '\n']) {
            text.replace("\r\n", " ").replace(['\r', '\n'], " ").into()
        } else {
            text
        };
        self
    }

    /** 帯の色を選ぶ。左端の印は中立の色で表示する。 */
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /** 右端の操作に、表示と読み上げで使う名前、押したときに呼ぶ処理を指定する。 */
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(
            Button::new((self.id.clone(), "action"), label)
                .variant(Variant::Secondary)
                .size(Size::Sm)
                .on_click(on_click),
        );
        self
    }
}

/// 帯の地。Badge の地(neutral は surface_sunken)と同じ色にすると印の形が消えるので、neutral は
/// surface_raised にする。字の色は tone に依らず text で、tone は地と印で伝える。
fn background(p: &Palette, tone: Tone) -> Color {
    match tone {
        Tone::Neutral => p.surface_raised,
        Tone::Info => p.info_soft,
        Tone::Danger => p.danger_soft,
        Tone::Success => p.success_soft,
    }
}

impl RenderOnce for Banner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        let bg = background(p, self.tone);
        div()
            .id(self.id)
            .flex()
            .items_center()
            .w_full()
            .h(px(HEIGHT))
            .flex_shrink_0()
            .gap(px(space::S2))
            .px(px(space::S2))
            .border_b_1()
            .border_color(hsla(p.border))
            .bg(hsla(bg))
            .role(if self.tone == Tone::Danger {
                gpui::Role::Alert
            } else {
                gpui::Role::Status
            })
            .aria_label(self.text.clone())
            .child(Badge::new(self.label).tone(self.tone))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font(sans(weight::REGULAR))
                    .text_size(px(text::SM))
                    .line_height(px(line::tight(text::SM)))
                    .text_color(hsla(p.text))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .when(!self.text.is_empty(), |el| el.child(self.text)),
            )
            .children(self.action.map(|button| div().flex_none().child(button)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::color::contrast, tokens::SCHEMES};

    #[test]
    fn text_is_readable_on_every_background() {
        for scheme in SCHEMES {
            for p in [&scheme.paper, &scheme.ink] {
                for tone in [Tone::Neutral, Tone::Info, Tone::Danger, Tone::Success] {
                    assert!(contrast(p.text, background(p, tone)) >= 4.5);
                }
                // 印の地(Badge の neutral)が帯の地と同じだと、印の形が消える。
                assert_ne!(background(p, Tone::Neutral), p.surface_sunken);
            }
        }
    }

    #[test]
    fn supports_an_empty_text_and_no_action() {
        let banner = Banner::new("banner-outside", "PR 外").text("");
        assert!(banner.text.is_empty());
        assert!(banner.action.is_none());
        assert!(banner.tone == Tone::Neutral);
    }

    #[test]
    fn keeps_the_text_on_one_line() {
        let banner = Banner::new("banner-outside", "PR 外").text("verify!\r\nから");
        assert_eq!(banner.text.as_ref(), "verify! から");
    }
}
