//! Tabs (`.lv-tabs-list` / `.lv-tab`) and the file tabs hunk-review needs (progress, the
//! "PR 外" mark, a divider between the PR's files and the others).
use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::button::Badge;
use super::{ActiveTheme, hsla, mono, sans};
use crate::core::line;
use crate::tokens::{radius, space, text, weight};

pub struct Tab {
    pub label: SharedString,
    /// A short count next to the label (`1/3`, `済`), in the mono face.
    pub progress: Option<SharedString>,
    /// A badge after the label (`PR 外`).
    pub badge: Option<SharedString>,
    /// Draw a divider before this tab (a new group).
    pub group_start: bool,
}

impl Tab {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            progress: None,
            badge: None,
            group_start: false,
        }
    }
    pub fn progress(mut self, progress: impl Into<SharedString>) -> Self {
        self.progress = Some(progress.into());
        self
    }
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }
    pub fn group_start(mut self) -> Self {
        self.group_start = true;
        self
    }
}

#[derive(IntoElement)]
pub struct Tabs {
    id: SharedString,
    tabs: Vec<Tab>,
    selected: usize,
}

impl Tabs {
    pub fn new(id: impl Into<SharedString>, tabs: Vec<Tab>, selected: usize) -> Self {
        Self {
            id: id.into(),
            tabs,
            selected,
        }
    }
}

impl RenderOnce for Tabs {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = *cx.palette();
        let items: Vec<AnyElement> = self
            .tabs
            .into_iter()
            .enumerate()
            .flat_map(|(i, tab)| {
                let selected = i == self.selected;
                let divider = tab.group_start.then(|| {
                    div()
                        .w(px(1.0))
                        .h(px(20.0))
                        .my(px(10.0))
                        .bg(hsla(p.border_strong))
                        .into_any_element()
                });
                let name = format!(
                    "{}{}{}",
                    tab.label,
                    tab.progress
                        .as_ref()
                        .map(|s| format!(" {s}"))
                        .unwrap_or_default(),
                    tab.badge
                        .as_ref()
                        .map(|s| format!(" {s}"))
                        .unwrap_or_default()
                );
                let item = div()
                    .id(SharedString::from(format!("{}-{i}", self.id)))
                    .role(gpui::Role::Tab)
                    .aria_selected(selected)
                    .aria_label(name)
                    .focusable()
                    .relative()
                    .rounded(px(radius::SM))
                    .border_2()
                    .border_color(gpui::transparent_black())
                    .focus_visible(move |s| s.border_color(hsla(p.focus)))
                    .flex()
                    .items_center()
                    .gap(px(space::S2))
                    .min_h(px(40.0))
                    .py(px(8.0))
                    .px(px(4.0))
                    .font(sans(if selected {
                        weight::BOLD
                    } else {
                        weight::REGULAR
                    }))
                    .text_size(px(text::MD))
                    .line_height(px(line::tight(text::MD)))
                    .whitespace_nowrap()
                    .text_color(hsla(if selected { p.text } else { p.muted }))
                    .hover(move |s| s.text_color(hsla(p.text)))
                    .child(tab.label)
                    .when_some(tab.progress, |el, progress| {
                        el.child(
                            div()
                                .font(mono(weight::REGULAR))
                                .text_size(px(text::MONO_MIN))
                                .text_color(hsla(p.muted))
                                .child(progress),
                        )
                    })
                    .when_some(tab.badge, |el, badge| el.child(Badge::new(badge)))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(2.0))
                            .when(selected, |bar| bar.bg(hsla(p.accent))),
                    )
                    .into_any_element();
                divider.into_iter().chain(std::iter::once(item))
            })
            .collect();
        // The 1px baseline under the list, with the active bar painted over it.
        div()
            .id(self.id.clone())
            .role(gpui::Role::TabList)
            .relative()
            .flex()
            .gap(px(space::S6))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(1.0))
                    .bg(hsla(p.border)),
            )
            .children(items)
    }
}
