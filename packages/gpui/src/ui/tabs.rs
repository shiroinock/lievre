//! Tabs (`.lv-tabs-list` / `.lv-tab`) and the file tabs hunk-review needs (progress, the
//! "PR 外" mark, a divider between the PR's files and the others).
//!
//! Choosing a tab is the caller's (controlled, as `selected` on the React side): `on_select`
//! hands over the index of the tab pressed, or chosen with the keys (Enter / Space on the
//! focused tab; ← → Home End move the focus and choose, as the WAI-ARIA tabs pattern with
//! automatic activation). Only the chosen tab is a Tab stop, so Tab leaves the list.
//!
//! Tabs that do not fit scroll sideways (the trackpad, or Shift and the wheel), and the chosen
//! tab is scrolled into view whenever it changes (pressed, chosen with the keys, or set by the
//! caller).
use std::rc::Rc;

use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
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

type OnSelect = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Tabs {
    id: SharedString,
    tabs: Vec<Tab>,
    selected: usize,
    on_select: Option<OnSelect>,
}

impl Tabs {
    pub fn new(id: impl Into<SharedString>, tabs: Vec<Tab>, selected: usize) -> Self {
        Self {
            id: id.into(),
            tabs,
            selected,
            on_select: None,
        }
    }

    /// Called with the index of the tab chosen (pressed, or with the keys). Without it, the tabs
    /// are only shown.
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

/// What a tab list keeps across frames: a focus handle per tab (so the keys can move the focus),
/// the sideways scroll, and the tab last scrolled into view.
#[derive(Default)]
struct State {
    focus: Vec<FocusHandle>,
    scroll: ScrollHandle,
    shown: Option<usize>,
}

/// The child of the scrolling row that tab `tab` is: dividers before group starts are children
/// too.
fn child_index(tabs: &[Tab], tab: usize) -> usize {
    tab + tabs[..=tab.min(tabs.len().saturating_sub(1))]
        .iter()
        .filter(|t| t.group_start)
        .count()
}

/// The tab the keys move to from `current`, among `count` tabs (none for other keys).
pub fn key_target(key: &str, current: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match key {
        "right" => Some(if current >= last { 0 } else { current + 1 }),
        "left" => Some(if current == 0 { last } else { current - 1 }),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = *cx.palette();
        let count = self.tabs.len();
        let selected_index = self.selected.min(count.saturating_sub(1));
        let state = window.use_keyed_state(
            SharedString::from(format!("{}-state", self.id)),
            cx,
            |_, _| State::default(),
        );
        let target = (count > 0).then(|| child_index(&self.tabs, selected_index));
        let (focus, scroll) = state.update(cx, |state, cx| {
            while state.focus.len() < count {
                state.focus.push(cx.focus_handle());
            }
            state.focus.truncate(count);
            // Scroll the chosen tab into view once each time it changes.
            if state.shown != target {
                if let Some(target) = target {
                    state.scroll.scroll_to_item(target);
                }
                state.shown = target;
            }
            let focus: Vec<FocusHandle> = state
                .focus
                .iter()
                .enumerate()
                .map(|(i, h)| h.clone().tab_stop(i == selected_index))
                .collect();
            (focus, state.scroll.clone())
        });
        let on_select = self.on_select.clone();
        let items: Vec<AnyElement> = self
            .tabs
            .into_iter()
            .enumerate()
            .flat_map(|(i, tab)| {
                let selected = i == selected_index;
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
                    .track_focus(&focus[i])
                    .flex_none()
                    .when_some(on_select.clone(), |el, f| {
                        el.cursor_pointer()
                            .on_click(move |_, window, cx| f(i, window, cx))
                    })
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
        // The 1px baseline under the list, with the active bar painted over it. The tabs scroll
        // in a row of their own above it, so the baseline stays the list's width.
        div()
            .id(self.id.clone())
            .role(gpui::Role::TabList)
            .when_some(self.on_select, |el, f| {
                el.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    // From the focused tab (the chosen one if the focus is elsewhere in the list).
                    let current = focus
                        .iter()
                        .position(|h| h.is_focused(window))
                        .unwrap_or(selected_index);
                    if let Some(next) = key_target(&event.keystroke.key, current, count) {
                        window.focus(&focus[next], cx);
                        f(next, window, cx);
                        cx.stop_propagation();
                    }
                })
            })
            .relative()
            .min_w_0()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(1.0))
                    .bg(hsla(p.border)),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{}-row", self.id)))
                    .track_scroll(&scroll)
                    .overflow_x_scroll()
                    .flex()
                    .gap(px(space::S6))
                    .children(items),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Tab, child_index, key_target};

    #[test]
    fn dividers_count_as_children_of_the_row() {
        let tabs = [Tab::new("a"), Tab::new("b").group_start(), Tab::new("c")];
        assert_eq!(
            (0..3).map(|i| child_index(&tabs, i)).collect::<Vec<_>>(),
            [0, 2, 3]
        );
    }

    #[test]
    fn the_arrows_wrap_and_home_end_jump() {
        assert_eq!(key_target("right", 0, 3), Some(1));
        assert_eq!(key_target("right", 2, 3), Some(0));
        assert_eq!(key_target("left", 0, 3), Some(2));
        assert_eq!(key_target("home", 2, 3), Some(0));
        assert_eq!(key_target("end", 0, 3), Some(2));
        assert_eq!(key_target("a", 0, 3), None);
        assert_eq!(key_target("right", 0, 0), None);
    }
}
