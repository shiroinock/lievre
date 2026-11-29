//! UnifiedDiff (hunk-review#1 L1, the first form of DiffLine): the whole diff of one file in one
//! column, built on CodeView's lines. Two number columns (base and head), the `+`/`−` sign, the
//! ground of added and deleted lines, the word emphasis, syntax colors looked up by each row's
//! line number, selecting and copying, and the event with where the pointer pressed. Every row
//! is kept; only the rows in view are drawn (uniform_list).
//!
//! The caller hands it a [`FileDiff`] (hunk-review builds one from `git diff -U3`); it never
//! diffs the files itself. The hunk gutter (L2) with the "viewed" checkbox is optional
//! ([`UnifiedDiff::show_hunks`]), off by default. The keys (copy, select all) are CodeView's:
//! call [`super::code_view::init`] once at startup.
use std::ops::Range;
use std::sync::Arc;

use gpui::{
    App, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, Modifiers, MouseButton, MouseDownEvent, ParentElement, Render, ScrollStrategy,
    SharedString, Styled, StyledText, UniformListScrollHandle, Window, div, prelude::FluentBuilder,
    px, uniform_list,
};

use super::code_view::{
    CELL, CONTEXT, Copy, NUMBER_GAP, SelectAll, Selecting, highlights, line_row, shown_selection,
};
use super::diff::{Band, GUTTER, Gutter, band_cell};
use super::{ActiveTheme, hsla, mono};
use crate::core::code::{Position, Selection, Tabs};
use crate::core::diff::{self, FileDiff, Kind};
use crate::core::line;
use crate::core::syntax::{Span, Syntax};
use crate::tokens::{Palette, radius, text, weight};

/// The width of the `+`/`−` column: the sign and a space.
pub const SIGN: f32 = 2.0 * CELL;

/// Lines longer than this (in bytes) are drawn in one color by default: a minified file's
/// one long line would otherwise be cut into thousands of colored runs each frame.
pub const COLOR_LIMIT: usize = 1000;

/// What UnifiedDiff tells its owner.
#[derive(Clone, Debug, PartialEq)]
pub enum UnifiedDiffEvent {
    /// The pointer pressed row `position.line` at byte `position.column` of its text, with
    /// `modifiers` held. `old` and `new` are the row's line numbers in base and head (1-based;
    /// `None` on the side the row is not in), for a jump to a definition in that file.
    Pressed {
        position: Position,
        old: Option<u32>,
        new: Option<u32>,
        modifiers: Modifiers,
    },
    /// The "viewed" checkbox of `hunk` was set to `viewed` (only with the hunk gutter shown).
    Viewed { hunk: usize, viewed: bool },
}

pub struct UnifiedDiff {
    diff: Arc<FileDiff>,
    /// Each row's text as drawn (tabs as spaces), with the map back to the source bytes.
    shown: Arc<Vec<(SharedString, Tabs)>>,
    /// Each row's syntax colors, in the drawn bytes.
    spans: Arc<Vec<Vec<Span>>>,
    /// Each row's changed middle (the word emphasis), in the drawn bytes.
    emphasis: Arc<Vec<Option<Range<usize>>>>,
    /// The base and head colors last given, kept to apply a new [`Self::set_color_limit`].
    colors: Option<(Arc<Vec<Vec<Span>>>, Arc<Vec<Vec<Span>>>)>,
    color_limit: Option<usize>,
    /// Digits of the widest line number (at least 3).
    digits: usize,
    hunks: bool,
    /// The "viewed" mark of each hunk (drawn only with the hunk gutter), one per hunk.
    viewed: Vec<bool>,
    selection: Option<Selection>,
    selecting: bool,
    focus: FocusHandle,
    pub scroll: UniformListScrollHandle,
}

impl EventEmitter<UnifiedDiffEvent> for UnifiedDiff {}

impl Focusable for UnifiedDiff {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl UnifiedDiff {
    /// The rows of `diff`, without colors (add them with [`Self::highlight`] or
    /// [`Self::set_spans`]).
    pub fn new(diff: FileDiff, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            diff: Arc::default(),
            shown: Arc::default(),
            spans: Arc::default(),
            emphasis: Arc::default(),
            colors: None,
            color_limit: Some(COLOR_LIMIT),
            digits: 3,
            hunks: false,
            viewed: Vec::new(),
            selection: None,
            selecting: false,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
        };
        view.set_diff(diff, cx);
        view
    }

    /// Replaces the diff (the selection, the colors and the "viewed" marks are dropped).
    pub fn set_diff(&mut self, diff: FileDiff, cx: &mut Context<Self>) {
        let shown: Vec<(SharedString, Tabs)> = diff
            .rows
            .iter()
            .map(|row| {
                let (text, tabs) = Tabs::expand(&row.text);
                (SharedString::from(text), tabs)
            })
            .collect();
        self.emphasis = Arc::new(
            diff::emphasis(&diff)
                .into_iter()
                .zip(&shown)
                .map(|(e, (_, tabs))| e.map(|r| tabs.shown(r.start)..tabs.shown(r.end)))
                .collect(),
        );
        let widest = diff
            .rows
            .iter()
            .flat_map(|r| [r.old, r.new])
            .flatten()
            .max()
            .unwrap_or(1);
        self.digits = (widest.max(1).ilog10() as usize + 1).max(3);
        self.viewed = vec![false; diff.hunks.len()];
        self.shown = Arc::new(shown);
        self.diff = Arc::new(diff);
        self.selection = None;
        self.colors = None;
        self.spans = Arc::default();
        cx.notify();
    }

    /// Colors the rows with `syntax`: the whole of `base` and `head` (the files the diff is
    /// between) are colored, and each row takes its line's colors (a deleted row from base, the
    /// others from head), so a line is colored as it parses in its file. This runs on the
    /// caller's thread: about 80 ms per 9000 lines of TypeScript, for each file. To keep it off
    /// the UI thread, run [`Syntax::highlight`] elsewhere and hand the results to
    /// [`Self::set_spans`].
    pub fn highlight(&mut self, base: &str, head: &str, syntax: &Syntax, cx: &mut Context<Self>) {
        self.set_spans(syntax.highlight(base), syntax.highlight(head), cx);
    }

    /// Sets the colors from [`Syntax::highlight`] of base and of head (by line, from 0). Empty
    /// lists draw the text in one color.
    pub fn set_spans(
        &mut self,
        base: Vec<Vec<Span>>,
        head: Vec<Vec<Span>>,
        cx: &mut Context<Self>,
    ) {
        self.colors = Some((Arc::new(base), Arc::new(head)));
        self.apply_colors();
        cx.notify();
    }

    /// Lines longer than `limit` bytes are drawn in one color (`None`: every line is colored).
    /// [`COLOR_LIMIT`] by default.
    pub fn set_color_limit(&mut self, limit: Option<usize>, cx: &mut Context<Self>) {
        self.color_limit = limit;
        self.apply_colors();
        cx.notify();
    }

    fn apply_colors(&mut self) {
        let Some((base, head)) = &self.colors else {
            self.spans = Arc::default();
            return;
        };
        let limit = self.color_limit.unwrap_or(usize::MAX);
        self.spans = Arc::new(
            self.diff
                .rows
                .iter()
                .zip(self.shown.iter())
                .map(|(row, (_, tabs))| {
                    if row.text.len() > limit {
                        return Vec::new();
                    }
                    let (side, n) = match row.kind {
                        Kind::Del => (base, row.old),
                        _ => (head, row.new),
                    };
                    let line = n
                        .and_then(|n| (n as usize).checked_sub(1))
                        .and_then(|i| side.get(i));
                    line.map_or_else(Vec::new, |spans| {
                        spans
                            .iter()
                            .map(|s| Span {
                                range: tabs.shown(s.range.start)..tabs.shown(s.range.end),
                                token: s.token,
                            })
                            .collect()
                    })
                })
                .collect(),
        );
    }

    /// Shows or hides the hunk gutter (L2): a band beside each hunk's changed rows, with the
    /// "viewed" checkbox and "+" at its top.
    pub fn show_hunks(&mut self, show: bool, cx: &mut Context<Self>) {
        self.hunks = show;
        cx.notify();
    }

    /// The "viewed" mark of each hunk.
    pub fn viewed(&self) -> &[bool] {
        &self.viewed
    }

    /// Sets the "viewed" marks (as restored from a saved review). Marks past the last hunk are
    /// dropped, and missing ones are not viewed.
    pub fn set_viewed(&mut self, mut viewed: Vec<bool>, cx: &mut Context<Self>) {
        viewed.resize(self.diff.hunks.len(), false);
        self.viewed = viewed;
        cx.notify();
    }

    pub fn diff(&self) -> &FileDiff {
        &self.diff
    }

    pub fn row_count(&self) -> usize {
        self.diff.rows.len()
    }

    pub fn selection(&self) -> Option<Selection> {
        self.selection
    }

    /// Selects rows and bytes in them (`Position::line` is a row).
    pub fn select(&mut self, selection: Option<Selection>, cx: &mut Context<Self>) {
        self.selection = selection;
        cx.notify();
    }

    /// The selected text (the rows' texts, without signs or numbers), or `None`.
    pub fn selected_text(&self) -> Option<String> {
        self.selection.filter(|s| !s.is_empty()).map(|s| {
            let texts: Vec<&str> = self.diff.rows.iter().map(|r| r.text.as_str()).collect();
            s.text(&texts)
        })
    }

    /// Scrolls so `row` (from 0) is at the top. [`FileDiff::row_of_new`] and
    /// [`FileDiff::row_of_old`] find the row of a line.
    pub fn scroll_to_line(&self, row: usize, cx: &mut Context<Self>) {
        self.scroll.scroll_to_item_strict(
            row.min(self.diff.rows.len().saturating_sub(1)),
            ScrollStrategy::Top,
        );
        cx.notify();
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.diff.rows.len().saturating_sub(1);
        let end = Position::new(last, self.diff.rows.get(last).map_or(0, |r| r.text.len()));
        self.select(
            Some(Selection {
                anchor: Position::default(),
                head: end,
            }),
            cx,
        );
    }

    /// The width of one number column: the widest number and the gap after it.
    pub fn number_width(&self) -> f32 {
        number_width(self.digits)
    }
}

/// The width of a number column for numbers of `digits` digits.
pub fn number_width(digits: usize) -> f32 {
    digits as f32 * CELL + NUMBER_GAP
}

impl Selecting for UnifiedDiff {
    fn selecting(&self) -> bool {
        self.selecting
    }

    fn press(
        &mut self,
        at: Position,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.selection = Some(match self.selection {
            Some(s) if event.modifiers.shift => Selection {
                anchor: s.anchor,
                head: at,
            },
            _ => Selection::caret(at),
        });
        self.selecting = true;
        let row = self.diff.rows.get(at.line);
        cx.emit(UnifiedDiffEvent::Pressed {
            position: at,
            old: row.and_then(|r| r.old),
            new: row.and_then(|r| r.new),
            modifiers: event.modifiers,
        });
        cx.notify();
    }

    fn drag(&mut self, at: Position, cx: &mut Context<Self>) {
        if let Some(s) = self.selection.as_mut().filter(|s| s.head != at) {
            s.head = at;
            cx.notify();
        }
    }
}

/// The ground of a row: none for context (the frame's `surface-raised`), the soft state colors
/// for deleted and added rows.
fn row_ground(p: &Palette, kind: Kind) -> Option<gpui::Hsla> {
    match kind {
        Kind::Context => None,
        Kind::Del => Some(hsla(p.danger_soft)),
        Kind::Add => Some(hsla(p.success_soft)),
    }
}

impl Render for UnifiedDiff {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.palette();
        let view = cx.entity();
        let diff = self.diff.clone();
        let shown = self.shown.clone();
        let spans = self.spans.clone();
        let emphasis = self.emphasis.clone();
        let selection = self.selection;
        let number = self.number_width();
        let hunks = self.hunks;
        let viewed = self.viewed.clone();
        let list = uniform_list("diff-lines", diff.rows.len(), move |range, _, _| {
            range
                .map(|i| {
                    let row = &diff.rows[i];
                    let (text, tabs) = &shown[i];
                    let selected = shown_selection(selection, i, row.text.len(), tabs);
                    let in_selection = selected.is_some();
                    let ground = match row.kind {
                        Kind::Del => p.diff_del_emphasis,
                        _ => p.diff_add_emphasis,
                    };
                    let styled = StyledText::new(text.clone()).with_highlights(highlights(
                        &p,
                        text,
                        spans.get(i).map_or(&[][..], |s| s),
                        selected,
                        emphasis[i].clone().map(|r| (r, ground)),
                    ));
                    // On a selected row the numbers are muted, as in CodeView.
                    let number_color = hsla(if in_selection { p.muted } else { p.subtle });
                    let number_cell = |n: Option<u32>| {
                        div()
                            .flex_none()
                            .w(px(number))
                            .pr(px(NUMBER_GAP))
                            .flex()
                            .justify_end()
                            .text_color(number_color)
                            .children(n.map(|n| SharedString::from(n.to_string())))
                    };
                    let (sign, sign_color) = match row.kind {
                        Kind::Del => ("−", p.danger),
                        Kind::Add => ("+", p.success),
                        Kind::Context => ("", p.text),
                    };
                    line_row(
                        view.clone(),
                        "diff-line",
                        i,
                        styled.layout().clone(),
                        tabs.clone(),
                    )
                    .when_some(row_ground(&p, row.kind), |el, bg| el.bg(bg))
                    .when(hunks, |el| el.child(band_cell(&p, row.hunk, &viewed)))
                    .child(div().flex_none().w(px(NUMBER_GAP)))
                    .child(number_cell(row.old))
                    .child(number_cell(row.new))
                    .child(
                        div()
                            .flex_none()
                            .w(px(SIGN))
                            .text_color(hsla(sign_color))
                            .child(sign),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(styled),
                    )
                })
                .collect::<Vec<_>>()
        })
        .when(hunks, |list| {
            let bands = (0..self.diff.hunks.len())
                .map(|h| Band {
                    rows: self.diff.hunks[h].rows.clone(),
                    label: self.diff.hunks[h].label(&self.diff.rows).into(),
                    header: self.diff.hunks[h].header().into(),
                    viewed: self.viewed.get(h).copied().unwrap_or(false),
                })
                .collect();
            let view = cx.entity().downgrade();
            list.with_decoration(Gutter::new(bands, move |hunk, viewed, cx| {
                view.update(cx, |this, cx| {
                    if let Some(mark) = this.viewed.get_mut(hunk) {
                        *mark = viewed;
                    }
                    cx.emit(UnifiedDiffEvent::Viewed { hunk, viewed });
                    cx.notify();
                })
                .ok();
            }))
        })
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .id("unified-diff")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::select_all))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.selecting = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.selecting = false),
            )
            .size_full()
            .font(mono(weight::REGULAR))
            .text_size(px(text::MONO_MIN))
            .line_height(px(line::body(text::MONO_MIN)))
            .text_color(hsla(p.code_variable))
            .bg(hsla(p.surface_raised))
            .border_1()
            .border_color(hsla(p.border))
            .rounded(px(radius::MD))
            .overflow_hidden()
            .child(list)
    }
}

/// The left edge of the code in a row, from the list's left edge (for the layout check).
pub fn code_left(digits: usize, hunks: bool) -> f32 {
    (if hunks { GUTTER } else { 0.0 }) + NUMBER_GAP + 2.0 * number_width(digits) + SIGN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_column_is_two_cells() {
        assert_eq!(SIGN, text::MONO_MIN);
        assert_eq!(code_left(3, false), 12.0 + 2.0 * (3.0 * 7.2 + 12.0) + 14.4);
    }
}
