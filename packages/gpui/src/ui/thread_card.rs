//! 範囲の引用とコメントのやり取りを表示するカード。
use gpui::{
    AnyElement, App, AvailableSpace, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px, relative, size,
};

use super::banner::one_line;
use super::button::{Badge, Tone};
use super::markdown::MarkdownText;
use super::{ActiveTheme, hsla, sans};
use crate::core::{line, plain_text::excerpt, thread as core};
use crate::tokens::{Palette, radius, space, text, weight};

pub use core::{
    AnswerMark, ThreadBadge, ThreadData, ThreadEntry, ThreadHeightCache, ThreadRole, ThreadState,
    ThreadTone,
};

/// カード本文を押したときの事象。`id` は `ThreadData::id`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadCardEvent {
    Clicked { id: String },
}

type OnClick = Box<dyn Fn(&ThreadCardEvent, &mut Window, &mut App) + 'static>;

/// コメント 1 スレッドの表示。選択や返事の状態は呼び出し側が持つ。
#[derive(IntoElement)]
pub struct ThreadCard {
    id: ElementId,
    data: ThreadData,
    selected: bool,
    footer: Option<AnyElement>,
    on_click: Option<OnClick>,
}

impl ThreadCard {
    /// GPUI の要素 ID と、表示するスレッドを渡す。
    pub fn new(id: impl Into<ElementId>, data: ThreadData) -> Self {
        Self {
            id: id.into(),
            data,
            selected: false,
            footer: None,
            on_click: None,
        }
    }

    /// 選んだカードは枠の色を強める。高さは同じ。
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// カードの末尾に、返信欄などの要素を置く。
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// 引用やコメントを押したときの処理を指定する。フッターにはその要素自身の操作が届く。
    pub fn on_click(
        mut self,
        f: impl Fn(&ThreadCardEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for ThreadCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.palette();
        let focus = hsla(palette.focus);
        let border = if self.selected {
            palette.accent
        } else {
            palette.border
        };
        let content =
            content(&self.data, cx)
                .id("thread-content")
                .when_some(self.on_click, |el, f| {
                    let label = accessible_label(&self.data, self.selected);
                    let event = ThreadCardEvent::Clicked { id: self.data.id };
                    el.focusable()
                        .tab_stop(true)
                        .role(gpui::Role::Button)
                        .aria_label(label)
                        .cursor_pointer()
                        // 枠と内側の間隔を負のマージンで相殺し、測った高さを保つ。
                        .p(px(2.0))
                        .m(px(-4.0))
                        .rounded(px(radius::MD))
                        .border_2()
                        .border_color(gpui::transparent_black())
                        .focus_visible(move |style| style.border_color(focus))
                        .on_click(move |_, window, cx| f(&event, window, cx))
                });
        div()
            .id(self.id)
            .w_full()
            .min_w_0()
            .flex_none()
            .flex()
            .flex_col()
            .p(px(core::PADDING))
            .gap(px(core::SECTION_GAP))
            .border(px(core::BORDER))
            .border_color(hsla(border))
            .rounded(px(radius::MD))
            .bg(hsla(palette.surface))
            .child(content)
            .children(
                self.footer
                    .map(|footer| div().flex_none().min_w_0().child(footer)),
            )
    }
}

fn accessible_label(data: &ThreadData, selected: bool) -> String {
    let author = data.entries.first().map(|entry| one_line(&entry.author));
    let quote = data.quote.as_deref().map(|quote| excerpt(quote, 48));
    author
        .as_deref()
        .into_iter()
        .chain(quote.as_deref())
        .chain([data.state.badge().label])
        .chain(selected.then_some("選択中"))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("、")
}

/// 指定した外幅でカードを組み、描画せずに高さを返す。フッターにはその要素の実高を渡す。
/// 同じ一覧を繰り返し測るときは `cache` を渡す。
pub fn thread_height(
    data: &ThreadData,
    width: Pixels,
    footer_height: Option<Pixels>,
    cache: Option<&mut ThreadHeightCache>,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let layout = core::ThreadLayout {
        width: width.into(),
        typography: cx.theme().typography,
        scale_factor: window.scale_factor(),
        footer_height: footer_height.map(f32::from),
    };
    let measure = |inner_width| {
        let width = px(inner_width);
        // Markdown のコード欄などに付く要素 ID を、実際に表示する側と分ける。
        window.with_element_namespace("thread-measure", |window| {
            content(data, cx)
                .id(gpui::SharedString::from(data.id.clone()))
                .w(width)
                .into_any_element()
                .layout_as_root(
                    size(AvailableSpace::Definite(width), AvailableSpace::MaxContent),
                    window,
                    cx,
                )
                .height
                .into()
        })
    };
    px(match cache {
        Some(cache) => cache.height(data, layout, measure),
        None => core::thread_height(layout, measure),
    })
}

fn content(data: &ThreadData, cx: &App) -> Div {
    let p = cx.palette();
    let body = cx.theme().typography.body;
    let quote = data
        .quote
        .as_deref()
        .map(core::quote_excerpt)
        .filter(|s| !s.is_empty());
    div()
        .min_w_0()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(core::SECTION_GAP))
        .font(sans(weight::REGULAR))
        .text_color(hsla(p.text))
        .text_size(px(body))
        .line_height(px(line::body(body)))
        .whitespace_normal()
        .child(
            div()
                .flex()
                .items_start()
                .justify_end()
                .gap(px(space::S2))
                .children(quote.map(|text| quote_element(text, p)))
                .child(badge(data.state.badge())),
        )
        .children(
            data.entries
                .iter()
                .enumerate()
                .map(|(index, entry)| entry_element(index, entry, p)),
        )
}

fn quote_element(quote: String, p: &Palette) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .rounded(px(radius::SM))
        .bg(hsla(p.surface_sunken))
        .child(div().flex_none().w(px(2.0)).bg(hsla(p.border)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(px(space::S2))
                .py(px(space::S1))
                .text_color(hsla(p.muted))
                .text_size(px(text::SM))
                .line_height(px(line::tight(text::SM)))
                // 幅に合わせて折り返し、3 行を超える部分は末尾の「…」に替える。
                .line_clamp(3)
                .text_ellipsis()
                .child(quote),
        )
}

fn entry_element(index: usize, entry: &ThreadEntry, p: &Palette) -> impl IntoElement {
    let name_weight = match entry.role {
        ThreadRole::Author => weight::BOLD,
        ThreadRole::Reply => weight::MEDIUM,
    };
    div()
        .id(("thread-entry", index))
        .flex()
        .flex_col()
        .gap(px(space::S1))
        .child(
            div()
                .flex()
                .items_center()
                .min_h(px(space::S6))
                .gap(px(space::S2))
                .text_size(px(text::XS))
                .line_height(px(line::body(text::XS)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font(sans(name_weight))
                        .child(one_line(&entry.author)),
                )
                .when(!entry.time.trim().is_empty(), |el| {
                    el.child(
                        div()
                            .min_w_0()
                            .max_w(relative(0.4))
                            .truncate()
                            .text_color(hsla(p.muted))
                            .child(one_line(&entry.time)),
                    )
                })
                .children(entry.answer.map(|answer| badge(answer.badge()))),
        )
        .child(MarkdownText::new(&entry.body))
}

fn badge(badge: ThreadBadge) -> Div {
    let tone = match badge.tone {
        ThreadTone::Neutral => Tone::Neutral,
        ThreadTone::Success => Tone::Success,
        ThreadTone::Info => Tone::Info,
        ThreadTone::Danger => Tone::Danger,
    };
    div()
        .min_w_0()
        .child(Badge::new(badge.label).tone(tone).truncate())
}
