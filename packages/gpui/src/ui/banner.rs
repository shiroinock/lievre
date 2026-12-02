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

/// 下の線 1px を除いた中が 40px で、32px の Button(Size::Sm)が上下 4px ずつ余白を残して収まる高さ。
const HEIGHT: f32 = 41.0;

/** 短い印と補足を一行で表示し、右端に操作を一つ置ける帯。neutral の地は面(surface)と同じ色で、下の 1px の線が本文との区切りになる。 */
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
        let label: SharedString = label.into();
        Self {
            id: id.into(),
            label: one_line(&label).into(),
            text: SharedString::default(),
            tone: Tone::Neutral,
            action: None,
        }
    }

    /** 印の右に置く短い補足。改行は空白にし、幅が足りないときは末尾を省略する。 */
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        let text: SharedString = text.into();
        self.text = one_line(&text).into();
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
        let label: SharedString = label.into();
        let label: SharedString = one_line(&label).into();
        self.action = Some(
            Button::new((self.id.clone(), "action"), label)
                .variant(Variant::Secondary)
                .size(Size::Sm)
                .on_click(on_click),
        );
        self
    }
}

/// 帯の地。印の Badge は常に neutral(surface_sunken)で、口の Secondary ボタンは surface_raised なので、
/// どの tone でもこの2色と違う地にする。字の色は tone に依らず text で、tone は地で伝える。
fn background(p: &Palette, tone: Tone) -> Color {
    match tone {
        Tone::Neutral => p.surface,
        Tone::Info => p.info_soft,
        Tone::Danger => p.danger_soft,
        Tone::Success => p.success_soft,
    }
}

/// 表示の並びを偽れる、向きを変える制御(埋め込み・上書き・分離・ALM)とゼロ幅の空白。
/// 絵文字や文字のつながりに使う ZWJ・ZWNJ と、LRM・RLM は残す。
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}' | '\u{061C}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// 見えない文字を除き、制御文字と空白を区切りとして、前後を落として続く空白を1つにする。
pub(super) fn one_line(text: &str) -> String {
    text.chars()
        .filter(|c| !invisible(*c))
        .collect::<String>()
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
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
            .overflow_hidden()
            .bg(hsla(bg))
            .role(gpui::Role::Status)
            .aria_label(
                [self.label.as_ref(), self.text.as_ref()]
                    .iter()
                    .filter(|part| !part.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" "),
            )
            .when(!self.label.is_empty(), |el| {
                el.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .child(Badge::new(self.label.clone())),
                )
            })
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
                // 印(Badge の neutral)と口(Secondary ボタン)の地と同じだと、形が消える。
                for tone in [Tone::Neutral, Tone::Info, Tone::Danger, Tone::Success] {
                    assert_ne!(background(p, tone), p.surface_sunken);
                    assert_ne!(background(p, tone), p.surface_raised);
                }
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
    fn blank_text_and_label_become_empty_or_one_line() {
        let banner = Banner::new("b", "PR\n外").text("\n ");
        assert!(banner.text.is_empty());
        assert_eq!(banner.label.as_ref(), "PR 外");
    }

    #[test]
    fn drops_invisible_direction_marks() {
        let banner = Banner::new("b", "").text("a\u{202E}b\u{200B}c\u{061C}");
        assert_eq!(banner.text.as_ref(), "abc");
        let family = "👨\u{200D}👩\u{200D}👧";
        assert_eq!(Banner::new("b", "").text(family).text.as_ref(), family);
        assert!(banner.label.is_empty());
    }

    #[test]
    fn keeps_the_text_on_one_line() {
        let banner = Banner::new("banner-outside", "PR 外").text("verify!\r\nから\u{2028}x\ty");
        assert_eq!(banner.text.as_ref(), "verify! から x y");
    }
}
