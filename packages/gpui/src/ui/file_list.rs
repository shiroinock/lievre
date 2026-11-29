//! The rows of the file list in the left strip (hunk-review#1 L5): FileListItem (the file's
//! name, its directory, its progress (`1/3`, `済`) and whether it is the open one) and
//! FileListGroup (the heading of a group, `PR (4)`).
//!
//! Both are plain elements: put them in a `div` for a short list or return them from a
//! `uniform_list` for a long one (every row is the control height, so the list can be uniform).
//! Which file is open is the caller's (controlled): `on_click` hands over the press (the mouse,
//! or Enter / Space on the focused row).
use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{ActiveTheme, hsla, mono, sans};
use crate::core::line;
use crate::tokens::{space, text, weight};

/// The accent line on the left of the open file (the open state never relies on the fill alone).
pub const SELECTED_EDGE: f32 = 2.0;
/// The focus ring, drawn inside the row (as the Tabs' ring).
const RING: f32 = 2.0;

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct FileListItem {
    id: ElementId,
    name: SharedString,
    directory: Option<SharedString>,
    progress: Option<SharedString>,
    selected: bool,
    show_focus: bool,
    on_click: Option<OnClick>,
}

impl FileListItem {
    /// A row for the file `name` (the last part of its path).
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            directory: None,
            progress: None,
            selected: false,
            show_focus: false,
            on_click: None,
        }
    }

    /// The directory the file is in (`src/ui`), shown after the name in a smaller, muted face.
    /// A long one is cut from its start, so the deepest folders stay in view.
    pub fn directory(mut self, directory: impl Into<SharedString>) -> Self {
        let directory = directory.into();
        self.directory = (!directory.is_empty()).then_some(directory);
        self
    }

    /// A short progress at the end of the row (`1/3`, `済`), in the mono face.
    pub fn progress(mut self, progress: impl Into<SharedString>) -> Self {
        self.progress = Some(progress.into());
        self
    }

    /// The open file: the `selected` ground, the accent line on the left and a bold name.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Draws the focus ring as if focused (for captures). Real focus uses focus_visible.
    pub fn show_focus(mut self) -> Self {
        self.show_focus = true;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for FileListItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let p = *theme.palette();
        let height = theme.density.control_height;
        let pad = theme.density.control_padding[1];
        let label = [
            Some(self.name.to_string()),
            self.directory.as_ref().map(|d| d.to_string()),
            self.progress.as_ref().map(|s| s.to_string()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        let focus = hsla(p.focus);
        let selected = self.selected;
        div()
            .id(self.id)
            .role(gpui::Role::ListBoxOption)
            .aria_selected(selected)
            .aria_label(label)
            .focusable()
            .tab_stop(true)
            .relative()
            .flex()
            .items_center()
            .gap(px(space::S2))
            .w_full()
            .h(px(height))
            .px(px(pad - RING))
            .border_2()
            .border_color(gpui::transparent_black())
            .focus_visible(move |s| s.border_color(focus))
            .when(self.show_focus, |el| el.border_color(focus))
            .when(selected, |el| el.bg(hsla(p.selected)))
            .when(!selected, |el| {
                let hover = hsla(p.surface_sunken);
                el.hover(move |s| s.bg(hover))
            })
            .when_some(self.on_click, |el, f| {
                el.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx))
            })
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(SELECTED_EDGE))
                    .when(selected, |edge| edge.bg(hsla(p.accent))),
            )
            .child(
                div()
                    .flex_none()
                    .font(sans(if selected {
                        weight::BOLD
                    } else {
                        weight::REGULAR
                    }))
                    .text_size(px(text::MD))
                    .line_height(px(line::tight(text::MD)))
                    .whitespace_nowrap()
                    .text_color(hsla(p.text))
                    .child(self.name),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font(sans(weight::REGULAR))
                    .text_size(px(text::SM))
                    .line_height(px(line::tight(text::SM)))
                    .text_color(hsla(p.muted))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_start()
                    .children(self.directory),
            )
            .children(self.progress.map(|progress| {
                div()
                    .flex_none()
                    .font(mono(weight::REGULAR))
                    .text_size(px(text::MONO_MIN))
                    .line_height(px(line::tight(text::MONO_MIN)))
                    .whitespace_nowrap()
                    .text_color(hsla(p.muted))
                    .child(progress)
            }))
    }
}

/// The heading of a group of files: its name and how many files it has (`PR (4)`).
#[derive(IntoElement)]
pub struct FileListGroup {
    id: ElementId,
    label: SharedString,
    count: Option<usize>,
}

impl FileListGroup {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            count: None,
        }
    }

    /// The number of files, shown as `(4)` after the name.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// The text of the heading.
    pub fn text(&self) -> String {
        match self.count {
            Some(n) => format!("{} ({n})", self.label),
            None => self.label.to_string(),
        }
    }
}

impl RenderOnce for FileListGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let p = *theme.palette();
        // The same height and side padding as the rows, so the names line up under the heading.
        let height = theme.density.control_height;
        let pad = theme.density.control_padding[1];
        let text = self.text();
        div()
            .id(self.id)
            .role(gpui::Role::Heading)
            .aria_label(text.clone())
            .flex()
            .items_end()
            .w_full()
            .h(px(height))
            .px(px(pad))
            .pb(px(space::S1))
            .font(sans(weight::BOLD))
            .text_size(px(text::XS))
            .line_height(px(line::body(text::XS)))
            .text_color(hsla(p.muted))
            .whitespace_nowrap()
            .child(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_heading_counts_its_files() {
        assert_eq!(FileListGroup::new("g", "PR").count(4).text(), "PR (4)");
        assert_eq!(FileListGroup::new("g", "開いた").text(), "開いた");
    }
}
