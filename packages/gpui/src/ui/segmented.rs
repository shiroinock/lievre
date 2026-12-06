//! SegmentedControl (hunk-review#1 L9): one of two or three short choices that change how the same
//! content is shown (1列｜左右), after `.lv-segmented` in lievre.css. To switch between different
//! contents use Tabs.
//!
//! Choosing is the caller's (controlled, as `selected` on Tabs): `on_select` hands over the index
//! of the item pressed, or chosen with the keys. As the React side's SegmentedControl: ← → ↑ ↓
//! Home End move the focus (disabling single items is GPUI-only), and Enter / Space chooses the focused item. The chosen item is the
//! Tab stop when enabled; otherwise the first enabled item is. Screen readers read a radio group.
use std::rc::Rc;

use gpui::{
    App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::button::Size;
use super::tabs::key_target;
use super::{ActiveTheme, hsla, sans};
use crate::core::line;
use crate::tokens::{radius, space, weight};

/// Read after the name and state of a disabled item: AccessKit's disabled state has no setter in
/// gpui's element API, so it is said in words (as Checkbox does).
const DISABLED: &str = "押せない";

type OnSelect = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct SegmentedControl {
    id: SharedString,
    label: SharedString,
    items: Vec<SharedString>,
    disabled: Vec<bool>,
    selected: usize,
    size: Size,
    on_select: Option<OnSelect>,
}

impl SegmentedControl {
    /// `label` names the group for screen readers (「見せ方」) and is not shown. Each item is a
    /// short word.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
    ) -> Self {
        let items: Vec<_> = items.into_iter().map(Into::into).collect();
        Self {
            id: id.into(),
            label: label.into(),
            disabled: vec![false; items.len()],
            items,
            selected,
            size: Size::Md,
            on_select: None,
        }
    }

    /// `Md` (the density's control height) by default; `Sm` is 32px.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Disables the items at the given zero-based indices. Out-of-range indices are ignored.
    pub fn disabled_items(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        for index in indices {
            if let Some(disabled) = self.disabled.get_mut(index) {
                *disabled = true;
            }
        }
        self
    }

    /// Called with the index of the item chosen. Without it, the items are only shown.
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

/// The next enabled item for the given navigation key (none for other keys). ↑ and ↓ are ← and →.
fn focus_target(key: &str, current: usize, disabled: &[bool]) -> Option<usize> {
    let step = match key {
        "home" => return disabled.iter().position(|&disabled| !disabled),
        "end" => return disabled.iter().rposition(|&disabled| !disabled),
        "up" => "left",
        "down" => "right",
        key => key,
    };
    let mut next = current;
    for _ in disabled {
        next = key_target(step, next, disabled.len())?;
        if !disabled[next] {
            return Some(next);
        }
    }
    None
}

fn tab_target(selected: usize, disabled: &[bool]) -> Option<usize> {
    if disabled.get(selected) == Some(&false) {
        Some(selected)
    } else {
        disabled.iter().position(|&disabled| !disabled)
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let p = *theme.palette();
        let (height, pad_x) = match self.size {
            Size::Md => (
                theme.density.control_height,
                theme.density.control_padding[1],
            ),
            Size::Sm => (32.0, 12.0),
        };
        let font_size = self.size.font_size();
        let count = self.items.len();
        let selected_index = self.selected.min(count.saturating_sub(1));
        let disabled = self.disabled;
        let tab_stop = tab_target(selected_index, &disabled);
        // A focus handle per item, kept across frames so the keys can move the focus.
        let state = window.use_keyed_state(
            SharedString::from(format!("{}-state", self.id)),
            cx,
            |_, _| Vec::<FocusHandle>::new(),
        );
        let focus = state.update(cx, |handles, cx| {
            while handles.len() < count {
                handles.push(cx.focus_handle());
            }
            handles.truncate(count);
            handles
                .iter()
                .enumerate()
                .map(|(i, h)| h.clone().tab_stop(Some(i) == tab_stop))
                .collect::<Vec<_>>()
        });
        let on_select = self.on_select.clone();
        let items: Vec<_> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                let selected = i == selected_index;
                let disabled = disabled[i];
                let (bg, border, fg) = match (selected, disabled) {
                    // A chosen item that is disabled keeps the accent edge and bold, but is sunken and muted.
                    (true, true) => (p.surface_sunken, p.accent, p.muted),
                    (false, true) => (p.surface_sunken, p.border, p.muted),
                    (true, false) => (p.selected, p.accent, p.text),
                    (false, false) => (p.surface, p.border_strong, p.muted),
                };
                div()
                    .id(SharedString::from(format!("{}-{i}", self.id)))
                    .role(gpui::Role::RadioButton)
                    .aria_label(label.clone())
                    .aria_toggled(if selected {
                        gpui::Toggled::True
                    } else {
                        gpui::Toggled::False
                    })
                    // Kept tracked even when disabled, so the keys still work if the focus is on it as it
                    // becomes disabled; it is no Tab stop and cannot be clicked.
                    .track_focus(&focus[i])
                    .when(disabled, |el| {
                        // A press must not move the focus here (tracked elements take it).
                        el.aria_description(DISABLED)
                            .cursor(gpui::CursorStyle::OperationNotAllowed)
                            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                                window.prevent_default()
                            })
                    })
                    .flex_none()
                    // The focus ring: 2px around the item's 1px edge, 2px away from it.
                    .p(px(2.0))
                    .m(px(-4.0))
                    .rounded(px(radius::MD + 4.0))
                    .border_2()
                    .border_color(gpui::transparent_black())
                    .focus_visible(move |s| s.border_color(hsla(p.focus)))
                    .when_some(on_select.clone().filter(|_| !disabled), |el, f| {
                        el.cursor_pointer()
                            .on_click(move |_, window, cx| f(i, window, cx))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(height))
                            .px(px(pad_x))
                            .rounded(px(radius::MD))
                            .border_1()
                            // The chosen item: the selected surface, the accent edge and bold,
                            // so it is not told by color alone.
                            .border_color(hsla(border))
                            .bg(hsla(bg))
                            .font(sans(if selected {
                                weight::BOLD
                            } else {
                                weight::REGULAR
                            }))
                            .text_size(px(font_size))
                            .line_height(px(line::tight(font_size)))
                            .whitespace_nowrap()
                            .text_color(hsla(fg))
                            .when(!disabled, |el| {
                                el.hover(move |s| s.text_color(hsla(p.text)))
                            })
                            .child(label),
                    )
            })
            .collect();
        div()
            .id(self.id.clone())
            .role(gpui::Role::RadioGroup)
            .aria_label(self.label)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let current = focus
                    .iter()
                    .position(|h| h.is_focused(window))
                    .unwrap_or(selected_index);
                if let Some(next) = focus_target(&event.keystroke.key, current, &disabled) {
                    window.focus(&focus[next], cx);
                    cx.stop_propagation();
                }
            })
            .flex()
            .flex_wrap()
            .gap(px(space::S1))
            .children(items)
    }
}

#[cfg(test)]
mod tests {
    use super::{focus_target, tab_target};

    #[test]
    fn the_arrows_move_both_ways_and_wrap() {
        for (key, from, to) in [
            ("right", 0, 1),
            ("down", 1, 0),
            ("left", 0, 1),
            ("up", 1, 0),
            ("home", 1, 0),
            ("end", 0, 1),
        ] {
            assert_eq!(
                focus_target(key, from, &[false; 2]),
                Some(to),
                "{key} from {from}"
            );
        }
        assert_eq!(focus_target("a", 0, &[false; 2]), None);
    }

    #[test]
    fn navigation_skips_disabled_items_at_both_ends_and_in_the_middle() {
        let disabled = [true, false, true, false, true];
        for (key, from, to) in [
            ("right", 1, 3),
            ("right", 3, 1),
            ("down", 3, 1),
            ("left", 3, 1),
            ("left", 1, 3),
            ("up", 1, 3),
            ("home", 3, 1),
            ("end", 1, 3),
        ] {
            assert_eq!(
                focus_target(key, from, &disabled),
                Some(to),
                "{key} from {from}"
            );
        }
    }

    #[test]
    fn navigation_has_no_target_without_enabled_items() {
        for key in ["left", "right", "up", "down", "home", "end"] {
            assert_eq!(focus_target(key, 0, &[true; 3]), None, "{key}");
            assert_eq!(focus_target(key, 0, &[]), None, "{key}");
        }
    }

    #[test]
    fn tab_prefers_the_selection_then_the_first_enabled_item() {
        let disabled = [true, false, true, false];
        assert_eq!(tab_target(3, &disabled), Some(3));
        assert_eq!(tab_target(2, &disabled), Some(1));
        assert_eq!(tab_target(0, &[true; 3]), None);
        assert_eq!(tab_target(0, &[]), None);
    }
}
