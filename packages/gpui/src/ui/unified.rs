//! UnifiedDiff (hunk-review#1 L1, the first form of DiffLine): the whole diff of one file in one
//! column, built on CodeView's lines. Two number columns (base and head), the `+`/`−` sign, the
//! ground of added and deleted lines, the word emphasis, syntax colors looked up by each row's
//! line number, selecting and copying, and the event with where the pointer pressed. Every row
//! is kept; only the rows in view are drawn (uniform_list).
//!
//! The caller hands it a [`FileDiff`] (hunk-review builds one from `git diff -U3`); it never
//! diffs the files itself. The hunk gutter (L2) with the "viewed" checkbox is optional
//! ([`UnifiedDiff::show_hunks`]), off by default. The keys (copy, select all) are CodeView's:
//! call [`super::code_view::init`] once at startup. The side-by-side view of the same diff is
//! [`super::split::SplitDiff`].
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, Modifiers, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, Render,
    ScrollStrategy, SharedString, Styled, UniformListScrollHandle, Window, div,
    prelude::FluentBuilder, px, uniform_list,
};

use super::code_view::{Copy, NUMBER_GAP, SelectAll, Selecting, line_row, shown_selection};
use super::diff::{
    BlockLayer, Blocks, GUTTER, Sheet, band_cell, code_cell, frame, number_cell, row_ground,
    selection_keys, sign_cell,
};
use super::{ActiveTheme, hover};
use crate::core::code::{Position, Selection};
use crate::core::diff::{self, FileDiff, Kind, Side};
use crate::core::syntax::{Span, Syntax};

pub use super::diff::{Block, BlockSide, COLOR_LIMIT, SIGN, number_width};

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
    /** ポインタの下の文字が変わった。新旧の行番号は Pressed と同じで、点は窓の座標。 */
    Hovered {
        position: Position,
        old: Option<u32>,
        new: Option<u32>,
        point: Point<Pixels>,
    },
    /** ポインタが文字から外れたか、押下やスクロールで hover が終わった。 */
    HoverEnded,
    /// The "viewed" checkbox of `hunk` was set to `viewed` (only with the hunk gutter shown).
    Viewed { hunk: usize, viewed: bool },
    /// The comment button of this hunk was activated.
    Comment { hunk: usize },
}

pub struct UnifiedDiff {
    sheet: Sheet,
    blocks: Rc<Blocks>,
    /// Each row's changed middle (the word emphasis), in the drawn bytes.
    emphasis: Arc<Vec<Option<Range<usize>>>>,
    selection: Option<Selection>,
    selecting: bool,
    hovered: Option<Position>,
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
            sheet: Sheet::default(),
            blocks: Rc::new(Blocks::new(Vec::new(), 0, Some)),
            emphasis: Arc::default(),
            selection: None,
            selecting: false,
            hovered: None,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
        };
        view.set_diff(diff, cx);
        view
    }

    /// Replaces the diff (the blocks, selection, colors and "viewed" marks are dropped).
    pub fn set_diff(&mut self, diff: FileDiff, cx: &mut Context<Self>) {
        self.hover(None, Point::default(), cx);
        let emphasis = diff::emphasis(&diff);
        self.sheet.set_diff(diff);
        self.blocks = Rc::new(Blocks::new(Vec::new(), self.row_count(), Some));
        self.emphasis = Arc::new(self.sheet.shown_emphasis(emphasis));
        self.selection = None;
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
        self.sheet.set_spans(base, head);
        cx.notify();
    }

    /// Lines longer than `limit` bytes are drawn in one color (`None`: every line is colored).
    /// [`COLOR_LIMIT`] by default.
    pub fn set_color_limit(&mut self, limit: Option<usize>, cx: &mut Context<Self>) {
        self.sheet.color_limit = limit;
        cx.notify();
    }

    /// Shows or hides the hunk gutter (L2): a band beside each hunk's changed rows, with the
    /// "viewed" checkbox and, if named with [`Self::set_comment_label`], a "+" at its top.
    pub fn show_hunks(&mut self, show: bool, cx: &mut Context<Self>) {
        self.sheet.hunks = show;
        cx.notify();
    }

    /// Sets the accessible name and tooltip of the gutter's comment buttons.
    /// The buttons are hidden until a non-blank name is set.
    pub fn set_comment_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.sheet.set_comment_label(label);
        cx.notify();
    }

    /// Replaces the blocks, keeping the caller's order after each row. Heights are measured
    /// by the caller in pixels and rounded up to whole rows in the list. Invalid anchors and
    /// non-positive or non-finite heights are ignored.
    /// A block that contains focus stays mounted when it scrolls out of view.
    pub fn set_blocks(&mut self, blocks: Vec<Block>, cx: &mut Context<Self>) {
        self.blocks = Rc::new(Blocks::new(blocks, self.row_count(), Some).keep_focus(&self.blocks));
        cx.notify();
    }

    /// The "viewed" mark of each hunk.
    pub fn viewed(&self) -> &[bool] {
        &self.sheet.viewed
    }

    /// Sets the "viewed" marks (as restored from a saved review). Marks past the last hunk are
    /// dropped, and missing ones are not viewed.
    pub fn set_viewed(&mut self, viewed: Vec<bool>, cx: &mut Context<Self>) {
        self.sheet.set_viewed(viewed);
        cx.notify();
    }

    pub fn diff(&self) -> &FileDiff {
        &self.sheet.diff
    }

    /// The number of diff rows, excluding blocks.
    pub fn row_count(&self) -> usize {
        self.sheet.diff.rows.len()
    }

    /// The number of uniform list rows, including the rows reserved for blocks.
    pub fn display_row_count(&self) -> usize {
        self.blocks.rows.count()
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
            let texts: Vec<&str> = self
                .sheet
                .diff
                .rows
                .iter()
                .map(|r| r.text.as_str())
                .collect();
            s.text(&texts)
        })
    }

    /// Scrolls so `row` (from 0) is at the top. [`FileDiff::row_of_new`] and
    /// [`FileDiff::row_of_old`] find the row of a line.
    pub fn scroll_to_line(&self, row: usize, cx: &mut Context<Self>) {
        self.scroll.scroll_to_item_strict(
            self.blocks
                .rows
                .display(row.min(self.row_count().saturating_sub(1))),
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
        let last = self.row_count().saturating_sub(1);
        let end = Position::new(
            last,
            self.sheet.diff.rows.get(last).map_or(0, |r| r.text.len()),
        );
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
        number_width(self.sheet.digits)
    }

    fn mark(&mut self, hunk: usize, viewed: bool, cx: &mut Context<Self>) {
        if let Some(mark) = self.sheet.viewed.get_mut(hunk) {
            *mark = viewed;
        }
        cx.emit(UnifiedDiffEvent::Viewed { hunk, viewed });
        cx.notify();
    }

    fn hover(
        &mut self,
        next: Option<((), Position)>,
        point: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let rows = &self.sheet.diff.rows;
        hover::emit(
            cx,
            &mut self.hovered,
            next.map(|(_, p)| p).filter(|p| p.line < rows.len()),
            |position| {
                let row = &rows[position.line];
                UnifiedDiffEvent::Hovered {
                    position,
                    old: row.old,
                    new: row.new,
                    point,
                }
            },
            UnifiedDiffEvent::HoverEnded,
        );
    }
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
        let row = self.sheet.diff.rows.get(at.line);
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

impl Render for UnifiedDiff {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.palette();
        let view = cx.entity();
        let sheet = self.sheet.clone();
        let blocks = self.blocks.clone();
        let emphasis = self.emphasis.clone();
        let selection = self.selection;
        let number = self.number_width();
        let targets = hover::Targets::new();
        let listener = targets.listener(view.clone(), Self::hover);
        let list = uniform_list(
            "diff-lines",
            self.display_row_count(),
            move |range, _, _| {
                range
                    .map(|at| {
                        let Some(i) = blocks.rows.line(at) else {
                            return blocks.spacer(at, &p, &sheet);
                        };
                        let row = &sheet.diff.rows[i];
                        let tabs = &sheet.shown[i].1;
                        let selected = shown_selection(selection, i, row.text.len(), tabs);
                        let in_selection = selected.is_some();
                        // One column: a deleted row is base's line, the others are head's.
                        let side = match row.kind {
                            Kind::Del => Side::Left,
                            _ => Side::Right,
                        };
                        let styled = sheet.styled(&p, i, side, selected, emphasis[i].clone());
                        let target = targets.line((), i, &styled, tabs);
                        line_row(
                            view.clone(),
                            "diff-line",
                            i,
                            styled.layout().clone(),
                            tabs.clone(),
                        )
                        .when_some(row_ground(&p, row.kind), |el, bg| el.bg(bg))
                        .when(sheet.hunks, |el| {
                            el.child(band_cell(&p, row.hunk, &sheet.viewed))
                        })
                        .child(div().flex_none().w(px(NUMBER_GAP)))
                        .child(number_cell(&p, number, row.old, in_selection))
                        .child(number_cell(&p, number, row.new, in_selection))
                        .child(sign_cell(&p, row))
                        .child(code_cell(styled).child(target))
                        .into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        )
        .when(self.sheet.hunks, |list| {
            let hunks = &self.sheet.diff.hunks;
            list.with_decoration(self.sheet.gutter(
                |h| self.blocks.rows.band(hunks[h].rows.clone()),
                cx.entity().downgrade(),
                Self::mark,
                |hunk| UnifiedDiffEvent::Comment { hunk },
            ))
        })
        .when(self.display_row_count() != self.row_count(), |list| {
            list.with_decoration(BlockLayer {
                blocks: self.blocks.clone(),
                hunks: self.sheet.hunks,
                split: false,
            })
        })
        .track_scroll(&self.scroll)
        .size_full();
        frame(
            &p,
            "unified-diff",
            &self.focus,
            self.sheet.hunks || self.display_row_count() != self.row_count(),
        )
        .on_action(cx.listener(Self::copy))
        .on_action(cx.listener(Self::select_all))
        .child(selection_keys(&self.focus))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, _| this.selecting = false),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _, _, _| this.selecting = false),
        )
        .child(listener)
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
    use crate::tokens::text;

    #[test]
    fn the_sign_column_is_two_cells() {
        assert_eq!(SIGN, text::MONO_MIN);
        assert_eq!(code_left(3, false), 12.0 + 2.0 * (3.0 * 7.2 + 12.0) + 14.4);
    }
}
