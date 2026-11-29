//! The file list of the left strip (hunk-review#1 L5): FileList (the list box), its rows
//! FileListItem (the file's name, its directory, its progress (`1/3`, `済`) and whether it is
//! the open one) and the group headings FileListGroup (`PR (4)`).
//!
//! Which file is open is the caller's (controlled, as Tabs): `on_select` hands over the index
//! of the file chosen (among the files, headings not counted): pressed, Enter / Space on the
//! focused row, or ↑ ↓ Home End, which move the focus and choose. Only the open file is a Tab
//! stop, so Tab leaves the list.
//!
//! Every row is drawn (no virtual list): a PR's files are hundreds at most. Each row is the
//! control height, so a virtual list can be put in later without changing the rows.
use std::rc::Rc;

use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use super::{ActiveTheme, hsla, mono, sans};
use crate::core::line;
use crate::tokens::{space, text, weight};

/// The accent line on the left of the open file (the open state never relies on the fill alone).
pub const SELECTED_EDGE: f32 = 2.0;
/// The focus ring, drawn inside the row (as the Tabs' ring).
const RING: f32 = 2.0;

/// One file of the list.
pub struct FileListItem {
    name: SharedString,
    directory: Option<SharedString>,
    progress: Option<SharedString>,
    show_focus: bool,
}

impl FileListItem {
    /// A row for the file `name` (the last part of its path).
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            directory: None,
            progress: None,
            show_focus: false,
        }
    }

    /// The directory the file is in (`src/ui`), shown after the name in a smaller, muted face.
    /// A long one is cut from its start, so the deepest folders stay in view.
    pub fn directory(mut self, directory: impl Into<SharedString>) -> Self {
        let directory = directory.into();
        self.directory = (!directory.is_empty()).then_some(directory);
        self
    }

    /// A short progress at the end of the row (`1/3`, `済`), in the mono face. It is never cut:
    /// a long name gives way first.
    pub fn progress(mut self, progress: impl Into<SharedString>) -> Self {
        self.progress = Some(progress.into());
        self
    }

    /// Draws the focus ring as if focused (for captures). Real focus uses focus_visible.
    pub fn show_focus(mut self) -> Self {
        self.show_focus = true;
        self
    }

    /// The accessible name: the name, the directory and the progress.
    pub fn label(&self) -> String {
        [
            Some(&self.name),
            self.directory.as_ref(),
            self.progress.as_ref(),
        ]
        .into_iter()
        .flatten()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(" ")
    }
}

/// The heading of a group of files: its name and how many files it has (`PR (4)`).
pub struct FileListGroup {
    label: SharedString,
    count: Option<usize>,
    level: usize,
}

impl FileListGroup {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            count: None,
            level: 3,
        }
    }

    /// The number of files, shown as `(4)` after the name.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// The heading's level for screen readers (3 by default: under the strip's own heading).
    pub fn level(mut self, level: usize) -> Self {
        self.level = level;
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

/// A row of the list: a group heading or a file.
pub enum FileListRow {
    Group(FileListGroup),
    Item(FileListItem),
}

impl From<FileListGroup> for FileListRow {
    fn from(group: FileListGroup) -> Self {
        Self::Group(group)
    }
}

impl From<FileListItem> for FileListRow {
    fn from(item: FileListItem) -> Self {
        Self::Item(item)
    }
}

type OnSelect = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The list box of files, with group headings between them.
#[derive(IntoElement)]
pub struct FileList {
    id: SharedString,
    rows: Vec<FileListRow>,
    selected: Option<usize>,
    on_select: Option<OnSelect>,
}

impl FileList {
    /// `selected` is the open file's index among the files (headings not counted), or `None`.
    pub fn new(
        id: impl Into<SharedString>,
        rows: Vec<FileListRow>,
        selected: Option<usize>,
    ) -> Self {
        Self {
            id: id.into(),
            rows,
            selected,
            on_select: None,
        }
    }

    /// Called with the index of the file chosen (pressed, or with the keys).
    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

/// The file the keys move to from `current` (`None`: no file has the focus), among `count`.
/// Unlike the tabs, the ends do not wrap (a list is read top to bottom).
pub fn key_target(key: &str, current: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match (key, current) {
        ("down", Some(i)) => Some((i + 1).min(last)),
        ("down", None) | ("home", _) => Some(0),
        ("up", Some(i)) => Some(i.saturating_sub(1)),
        ("up", None) | ("end", _) => Some(last),
        _ => None,
    }
}

impl RenderOnce for FileList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let p = *theme.palette();
        let height = theme.density.control_height;
        let pad = theme.density.control_padding[1];
        let count = self
            .rows
            .iter()
            .filter(|r| matches!(r, FileListRow::Item(_)))
            .count();
        let selected = self.selected.filter(|&s| s < count);
        // One focus handle per file, kept across frames, so the keys can move the focus.
        let handles = window.use_keyed_state(
            SharedString::from(format!("{}-focus", self.id)),
            cx,
            |_, _| Vec::<FocusHandle>::new(),
        );
        let focus: Vec<FocusHandle> = handles.update(cx, |handles, cx| {
            while handles.len() < count {
                handles.push(cx.focus_handle());
            }
            handles.truncate(count);
            // The open file is the Tab stop; with none open, the first file is.
            let stop = selected.unwrap_or(0);
            handles
                .iter()
                .enumerate()
                .map(|(i, h)| h.clone().tab_stop(i == stop))
                .collect()
        });
        let focus_ring = hsla(p.focus);
        let mut index = 0;
        let rows: Vec<AnyElement> = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(r, row)| match row {
                FileListRow::Group(group) => {
                    let text = group.text();
                    div()
                        .id((SharedString::from(format!("{}-group", self.id)), r))
                        .role(gpui::Role::Heading)
                        .aria_level(group.level)
                        .aria_label(text.clone())
                        .flex()
                        .items_end()
                        .w_full()
                        .h(px(height))
                        // The same side padding as the rows, so the names line up under it.
                        .px(px(pad))
                        .pb(px(space::S1))
                        .font(sans(weight::BOLD))
                        .text_size(px(text::XS))
                        .line_height(px(line::body(text::XS)))
                        .text_color(hsla(p.muted))
                        .whitespace_nowrap()
                        .child(text)
                        .into_any_element()
                }
                FileListRow::Item(item) => {
                    let i = index;
                    index += 1;
                    let is_selected = selected == Some(i);
                    let label = item.label();
                    div()
                        .id((SharedString::from(format!("{}-file", self.id)), i))
                        .role(gpui::Role::ListBoxOption)
                        .aria_selected(is_selected)
                        .aria_label(label)
                        .track_focus(&focus[i])
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(space::S2))
                        .w_full()
                        .h(px(height))
                        .px(px(pad - RING))
                        .border_2()
                        .border_color(gpui::transparent_black())
                        .focus_visible(move |s| s.border_color(focus_ring))
                        .when(item.show_focus, |el| el.border_color(focus_ring))
                        .when(is_selected, |el| el.bg(hsla(p.selected)))
                        .when(!is_selected, |el| {
                            let hover = hsla(p.surface_sunken);
                            el.hover(move |s| s.bg(hover))
                        })
                        .when_some(self.on_select.clone(), |el, f| {
                            el.cursor_pointer()
                                .on_click(move |_, window, cx| f(i, window, cx))
                        })
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(px(SELECTED_EDGE))
                                .when(is_selected, |edge| edge.bg(hsla(p.accent))),
                        )
                        // The name gives way to the progress (cut with "…"); the directory
                        // (basis 0) is cut to nothing first.
                        .child(
                            div()
                                .flex_initial()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .font(sans(if is_selected {
                                    weight::BOLD
                                } else {
                                    weight::REGULAR
                                }))
                                .text_size(px(text::MD))
                                .line_height(px(line::tight(text::MD)))
                                .whitespace_nowrap()
                                .text_color(hsla(p.text))
                                .child(item.name),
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
                                .children(item.directory),
                        )
                        .children(item.progress.map(|progress| {
                            div()
                                .flex_none()
                                .font(mono(weight::REGULAR))
                                .text_size(px(text::MONO_MIN))
                                .line_height(px(line::tight(text::MONO_MIN)))
                                .whitespace_nowrap()
                                .text_color(hsla(p.muted))
                                .child(progress)
                        }))
                        .into_any_element()
                }
            })
            .collect();
        div()
            .id(self.id.clone())
            .role(gpui::Role::ListBox)
            .when_some(self.on_select, |el, f| {
                el.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let current = focus.iter().position(|h| h.is_focused(window));
                    if let Some(next) = key_target(&event.keystroke.key, current, count) {
                        window.focus(&focus[next], cx);
                        f(next, window, cx);
                        cx.stop_propagation();
                    }
                })
            })
            .flex()
            .flex_col()
            .w_full()
            .children(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_heading_counts_its_files() {
        assert_eq!(FileListGroup::new("PR").count(4).text(), "PR (4)");
        assert_eq!(FileListGroup::new("開いた").text(), "開いた");
    }

    #[test]
    fn the_keys_stop_at_the_ends() {
        assert_eq!(key_target("down", Some(0), 3), Some(1));
        assert_eq!(key_target("down", Some(2), 3), Some(2));
        assert_eq!(key_target("up", Some(0), 3), Some(0));
        assert_eq!(key_target("home", Some(2), 3), Some(0));
        assert_eq!(key_target("end", None, 3), Some(2));
        assert_eq!(key_target("down", None, 3), Some(0));
        assert_eq!(key_target("left", Some(1), 3), None);
        assert_eq!(key_target("down", None, 0), None);
    }

    #[test]
    fn the_name_read_out_has_the_directory_and_progress() {
        let item = FileListItem::new("hunk.rb")
            .directory("app")
            .progress("1/3");
        assert_eq!(item.label(), "hunk.rb app 1/3");
        assert_eq!(FileListItem::new("a").directory("").label(), "a");
    }
}
