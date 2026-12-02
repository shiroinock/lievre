//! 窓の下に置く一行の帯。
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::banner::one_line;
use super::button::{Badge, Button};
use super::kbd::Kbd;
use super::{ActiveTheme, hsla, mono, sans};
use crate::core::line;
use crate::tokens::{space, text, weight};

pub use super::button::Tone;

/** 上の区切り線を含む帯の高さ。24px のボタンとフォーカスの枠が収まる。 */
pub const HEIGHT: f32 = 36.0;

/** 窓の下に短い状態や操作を左右に並べる一行の帯。 */
#[derive(IntoElement)]
pub struct StatusBar {
    id: ElementId,
    start: Vec<AnyElement>,
    end: Vec<AnyElement>,
}

impl StatusBar {
    /** 帯を識別する ID を指定する。 */
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            start: Vec::new(),
            end: Vec::new(),
        }
    }

    /** 左の並びの末尾に部品を足す。高さは 24px までの要素(StatusItem・KeyHint)を置く。これより高い要素は上下が切れる。 */
    pub fn start(mut self, item: impl IntoElement) -> Self {
        self.start.push(item.into_any_element());
        self
    }

    /** 右の並びの末尾に部品を足す。高さは 24px までの要素(StatusItem・KeyHint)を置く。これより高い要素は上下が切れる。 */
    pub fn end(mut self, item: impl IntoElement) -> Self {
        self.end.push(item.into_any_element());
        self
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        // 区画の内側にボタンのフォーカス枠が張り出す分を空ける。
        let group = || {
            div()
                .flex()
                .items_center()
                .min_w_0()
                .h_full()
                .gap(px(space::S2))
                .p(px(space::S1))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
        };
        div()
            .id(self.id)
            .role(gpui::Role::Status)
            .aria_label("状態")
            .w_full()
            .h(px(HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(space::S2))
            .px(px(space::S2))
            .border_t_1()
            .border_color(hsla(p.border))
            .bg(hsla(p.surface))
            .overflow_hidden()
            .children((!self.start.is_empty()).then(|| group().children(self.start)))
            .children((!self.end.is_empty()).then(|| group().ml_auto().children(self.end)))
    }
}

/** 帯に置く短い文字、状態の印、または操作。 */
#[derive(IntoElement)]
pub struct StatusItem(Item);

enum Item {
    Text(SharedString),
    Badge(Badge),
    Button(Button),
}

impl StatusItem {
    /** ハッシュなどの短い文字を等幅で表示する。 */
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self(Item::Text(one_line(&text.into()).into()))
    }

    /** 状態を示す短い印に tone を付ける。 */
    pub fn badge(label: impl Into<SharedString>, tone: Tone) -> Self {
        Self(Item::Badge(
            Badge::new(one_line(&label.into())).tone(tone).truncate(),
        ))
    }

    /** 帯に収まるボタンを置き、押したときに処理を呼ぶ。 */
    pub fn button(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self(Item::Button(
            Button::new(id, one_line(&label.into()))
                .compact_label()
                .on_click(on_click),
        ))
    }
}

impl RenderOnce for StatusItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        match self.0 {
            Item::Text(label) => div()
                .min_w_0()
                .truncate()
                .font(mono(weight::REGULAR))
                .text_size(px(text::MONO_MIN))
                .line_height(px(line::body(text::MONO_MIN)))
                .text_color(hsla(cx.palette().muted))
                .child(label)
                .into_any_element(),
            Item::Badge(badge) => badge.into_any_element(),
            Item::Button(button) => button.into_any_element(),
        }
    }
}

/** キーキャップと、そのキーで行う操作の短い名前。 */
#[derive(IntoElement)]
pub struct KeyHint {
    key: SharedString,
    label: SharedString,
}

impl KeyHint {
    /** キーの名前と、その後ろに並べる操作の名前を指定する。 */
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: one_line(&key.into()).into(),
            label: one_line(&label.into()).into(),
        }
    }
}

impl RenderOnce for KeyHint {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .min_w_0()
            .overflow_hidden()
            .gap(px(space::S1))
            .child(Kbd::new(self.key))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font(sans(weight::REGULAR))
                    .text_size(px(text::SM))
                    .line_height(px(line::tight(text::SM)))
                    .text_color(hsla(cx.palette().subtle))
                    .child(self.label),
            )
    }
}

#[cfg(test)]
mod tests {
    use crate::{core::color::contrast, tokens::SCHEMES};

    #[test]
    fn labels_are_readable_on_the_bar() {
        for scheme in SCHEMES {
            for p in [&scheme.paper, &scheme.ink] {
                assert!(contrast(p.muted, p.surface) > 4.5);
                assert!(contrast(p.subtle, p.surface) > 4.5);
            }
        }
    }
}
