//! SplitDiff (hunk-review#1 L8): the whole diff of one file side by side, base on the left and
//! head on the right, in one virtualised list whose every row holds both columns, so the two never
//! drift apart. Context lines sit at the same height; inside a run of changes the deleted and added
//! lines are paired top to bottom, and the shorter side is filled with empty cells
//! (`diff-filler`: no number, no text) so every line of both files is shown, to the end. The word
//! emphasis compares only the two lines that sit side by side.
//!
//! It draws the same [`FileDiff`] with the same lines, colors and hunk gutter as
//! [`super::unified::UnifiedDiff`], and keeps the "viewed" marks the same way (one per hunk), so a
//! caller switches views by handing [`SplitDiff::set_viewed`] what the other view's `viewed` gave.
//!
//! A selection stays in the column it started in: it selects and copies that file's lines, passing
//! over the empty cells. Positions are rows of the diff, as in UnifiedDiff (`FileDiff::row_of_new`
//! and `row_of_old` find a line's row). The keys (copy, select all) are CodeView's: call
//! [`super::code_view::init`] once at startup.
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, ClipboardItem, Context, Div, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels,
    Point, Render, ScrollStrategy, SharedString, Styled, TextLayout, UniformListScrollHandle,
    Window, div, prelude::FluentBuilder, px, uniform_list,
};

use super::code_view::{Copy, NUMBER_GAP, SelectAll, position_in, shown_selection};
use super::diff::{
    BlockLayer, Blocks, GUTTER, ROW, SIGN, Sheet, band_cell, code_cell, frame, number_cell,
    number_width, row_ground, selection_keys, sign_cell, split_columns,
};
use super::{ActiveTheme, hover, hsla, sans};
use crate::core::code::{Position, Selection, Tabs};
use crate::core::diff::{self, FileDiff, SplitRow};
use crate::core::line;
use crate::core::syntax::{Span, Syntax};
use crate::tokens::{Palette, space, text, weight};

pub use crate::core::diff::Side;

pub use super::diff::{Block, BlockSide, DIVIDER};

/// What SplitDiff tells its owner.
#[derive(Clone, Debug, PartialEq)]
pub enum SplitDiffEvent {
    /// The pointer pressed a line in the column of `side`: row `position.line` of the diff at byte
    /// `position.column` of its text, with `modifiers` held. `old` and `new` are the row's line
    /// numbers in base and head (1-based; `None` on the side the row is not in). A press on an
    /// empty cell is no line, and sends nothing.
    Pressed {
        side: Side,
        position: Position,
        old: Option<u32>,
        new: Option<u32>,
        modifiers: Modifiers,
    },
    /** ポインタの下の文字や欄が変わった。新旧の行番号は Pressed と同じで、点は窓の座標。 */
    Hovered {
        side: Side,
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

/// The rows of the view, made once for a diff.
#[derive(Default)]
struct Pairs {
    rows: Vec<SplitRow>,
    /// Each hunk's band, in rows of the view.
    bands: Vec<Range<usize>>,
    /// The view's row of each row of the diff.
    at: Vec<usize>,
    /// Each diff row's changed middle (the word emphasis), in the drawn bytes.
    emphasis: Vec<Option<Range<usize>>>,
}

pub struct SplitDiff {
    sheet: Sheet,
    headers: Option<(SharedString, SharedString)>,
    pairs: Arc<Pairs>,
    blocks: Rc<Blocks>,
    /// The selection and the column it is in.
    selection: Option<(Side, Selection)>,
    /// The column the held pointer is selecting in.
    selecting: Option<Side>,
    hovered: Option<(Side, Position)>,
    /// Where the held pointer started, when it started on an empty cell and so selects nothing
    /// yet.
    from_filler: Option<(Side, Position)>,
    focus: FocusHandle,
    pub scroll: UniformListScrollHandle,
}

impl EventEmitter<SplitDiffEvent> for SplitDiff {}

impl Focusable for SplitDiff {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SplitDiff {
    /// The rows of `diff`, without colors (add them with [`Self::highlight`] or
    /// [`Self::set_spans`]).
    pub fn new(diff: FileDiff, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            sheet: Sheet::default(),
            headers: None,
            pairs: Arc::default(),
            blocks: Rc::new(Blocks::new(Vec::new(), 0, Some)),
            selection: None,
            selecting: None,
            hovered: None,
            from_filler: None,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
        };
        view.set_diff(diff, cx);
        view
    }

    /// Replaces the diff (the blocks, selection, colors and "viewed" marks are dropped).
    pub fn set_diff(&mut self, diff: FileDiff, cx: &mut Context<Self>) {
        self.hover(None, Point::default(), cx);
        let (rows, bands) = diff::split(&diff);
        let at = diff::split_positions(&rows, diff.rows.len());
        let emphasis = diff::split_emphasis(&diff, &rows);
        self.sheet.set_diff(diff);
        self.pairs = Arc::new(Pairs {
            rows,
            bands,
            at,
            emphasis: self.sheet.shown_emphasis(emphasis),
        });
        self.blocks = Rc::new(Blocks::new(Vec::new(), self.row_count(), Some));
        self.selection = None;
        self.selecting = None;
        self.from_filler = None;
        cx.notify();
    }

    /// Colors the rows with `syntax`: the whole of `base` colors the left column and the whole of
    /// `head` the right, each row by its line number there. This runs on the caller's thread, as
    /// [`super::unified::UnifiedDiff::highlight`].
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
    /// [`super::diff::COLOR_LIMIT`] by default.
    pub fn set_color_limit(&mut self, limit: Option<usize>, cx: &mut Context<Self>) {
        self.sheet.color_limit = limit;
        cx.notify();
    }

    /// Shows or hides the hunk gutter (L2): one band, left of the left column, beside each hunk's
    /// rows in both columns, with the "viewed" checkbox and, if named with
    /// [`Self::set_comment_label`], a "+" at its top.
    pub fn show_hunks(&mut self, show: bool, cx: &mut Context<Self>) {
        self.sheet.hunks = show;
        cx.notify();
    }

    /// Sets the left and right column headers above the scrolling rows. `None` hides the header
    /// row and is the default.
    pub fn set_headers(
        &mut self,
        headers: Option<(SharedString, SharedString)>,
        cx: &mut Context<Self>,
    ) {
        self.headers = headers;
        cx.notify();
    }

    /// Sets the accessible name and tooltip of the gutter's comment buttons.
    /// The buttons are hidden until a non-blank name is set.
    pub fn set_comment_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.sheet.set_comment_label(label);
        cx.notify();
    }

    /// Replaces the blocks. Anchors are indices into `FileDiff::rows`, and blocks after the
    /// same pair (including anchors on different sides) stay in the caller's order. Heights
    /// are measured in pixels by the caller, then rounded up to whole rows in the list.
    /// Invalid anchors and non-positive or non-finite heights are ignored.
    /// A block that contains focus stays mounted when it scrolls out of view.
    pub fn set_blocks(&mut self, blocks: Vec<Block>, cx: &mut Context<Self>) {
        self.blocks = Rc::new(
            Blocks::new(blocks, self.row_count(), |row| {
                self.pairs.at.get(row).copied()
            })
            .keep_focus(&self.blocks),
        );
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

    /// The number of pairs of diff lines, excluding blocks.
    pub fn row_count(&self) -> usize {
        self.pairs.rows.len()
    }

    /// The number of uniform list rows, including the rows reserved for blocks.
    pub fn display_row_count(&self) -> usize {
        self.blocks.rows.count()
    }

    /// The rows drawn: the diff's row in each column.
    pub fn rows(&self) -> &[SplitRow] {
        &self.pairs.rows
    }

    /// The paired rows of `hunk`'s band, excluding blocks.
    pub fn band(&self, hunk: usize) -> Range<usize> {
        self.pairs.bands[hunk].clone()
    }

    /// The selection and the column it is in (`Position::line` is a row of the diff).
    pub fn selection(&self) -> Option<(Side, Selection)> {
        self.selection
    }

    /// Selects rows of the diff and bytes in them, in the column of `side`. Rows between the two
    /// ends that are not in that column are passed over.
    pub fn select(&mut self, selection: Option<(Side, Selection)>, cx: &mut Context<Self>) {
        self.selection = selection;
        cx.notify();
    }

    /// The selected text (the lines of the selected column, without signs or numbers), or `None`.
    pub fn selected_text(&self) -> Option<String> {
        let (side, selection) = self.selection.filter(|(_, s)| !s.is_empty())?;
        let rows = &self.sheet.diff.rows;
        let texts: Vec<&str> = rows.iter().map(|r| r.text.as_str()).collect();
        Some(selection.text_where(&texts, |i| side.has(rows[i].kind)))
    }

    /// Scrolls so the drawn row that shows `row` of the diff (from 0) is at the top.
    /// [`FileDiff::row_of_new`] and [`FileDiff::row_of_old`] find the row of a line.
    pub fn scroll_to_line(&self, row: usize, cx: &mut Context<Self>) {
        let last = self.pairs.at.len().saturating_sub(1);
        let at = self.pairs.at.get(row.min(last)).copied().unwrap_or(0);
        self.scroll
            .scroll_to_item_strict(self.blocks.rows.display(at), ScrollStrategy::Top);
        cx.notify();
    }

    /// The width of a column's line numbers: the widest number of either file and the gap after
    /// it (the same in both columns).
    pub fn number_width(&self) -> f32 {
        number_width(self.sheet.digits)
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// Selects the whole file of the column the selection is in (head's when there is none; the
    /// other file when that one has no lines, as for a new or a deleted file).
    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        let side = self.selection.map_or(Side::Right, |(side, _)| side);
        let other = match side {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        };
        let rows = &self.sheet.diff.rows;
        let all = [side, other].into_iter().find_map(|side| {
            let first = rows.iter().position(|r| side.has(r.kind))?;
            let last = rows.iter().rposition(|r| side.has(r.kind))?;
            let anchor = Position::new(first, 0);
            let head = Position::new(last, rows[last].text.len());
            Some((side, Selection { anchor, head }))
        });
        self.select(all, cx);
    }

    /// Where a selection from `anchor` reaches when the pointer is on the empty cell of drawn row
    /// `at`: the end of the line above it in that column, or the start of the line below when
    /// the line above is before the anchor (dragging upwards) or there is none.
    fn beside_filler(&self, side: Side, at: usize, anchor: Option<Position>) -> Option<Position> {
        let rows = &self.pairs.rows;
        let above = rows[..at].iter().rev().find_map(|r| r.row(side));
        let below = rows[at..].iter().find_map(|r| r.row(side));
        let above = above.map(|i| Position::new(i, self.sheet.diff.rows[i].text.len()));
        let below = below.map(|i| Position::new(i, 0));
        match (above, below) {
            (Some(above), Some(below)) if anchor.is_some_and(|a| above < a) => Some(below),
            (above, below) => above.or(below),
        }
    }

    /// The pointer went down in the column of `side`, on a line (`line`) or on the empty cell of
    /// drawn row `at`.
    fn press(
        &mut self,
        side: Side,
        at: usize,
        line: Option<Position>,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        // Shift extends a selection of the same column.
        let anchor = self
            .selection
            .filter(|(s, _)| event.modifiers.shift && *s == side)
            .map(|(_, s)| s.anchor);
        let head = line.or_else(|| self.beside_filler(side, at, anchor));
        self.selecting = Some(side);
        self.from_filler = None;
        self.selection = match (anchor, head) {
            (Some(anchor), Some(head)) => Some((side, Selection { anchor, head })),
            (None, Some(head)) if line.is_some() => Some((side, Selection::caret(head))),
            // An empty cell: nothing is selected until the pointer is dragged to a line.
            (None, Some(head)) => {
                self.from_filler = Some((side, head));
                None
            }
            (_, None) => None,
        };
        if let Some(position) = line {
            let row = &self.sheet.diff.rows[position.line];
            cx.emit(SplitDiffEvent::Pressed {
                side,
                position,
                old: row.old,
                new: row.new,
                modifiers: event.modifiers,
            });
        }
        cx.notify();
    }

    fn drag(&mut self, side: Side, head: Position, cx: &mut Context<Self>) {
        let anchor = match (self.selection, self.from_filler) {
            (Some((s, selection)), _) if s == side => {
                if selection.head == head {
                    return;
                }
                selection.anchor
            }
            (None, Some((s, start))) if s == side && start != head => start,
            _ => return,
        };
        self.selection = Some((side, Selection { anchor, head }));
        cx.notify();
    }

    /// The anchor a drag extends from, in the column `side`.
    fn anchor(&self, side: Side) -> Option<Position> {
        self.selection
            .filter(|(s, _)| *s == side)
            .map(|(_, s)| s.anchor)
            .or(self.from_filler.filter(|(s, _)| *s == side).map(|(_, p)| p))
    }

    fn mark(&mut self, hunk: usize, viewed: bool, cx: &mut Context<Self>) {
        if let Some(mark) = self.sheet.viewed.get_mut(hunk) {
            *mark = viewed;
        }
        cx.emit(SplitDiffEvent::Viewed { hunk, viewed });
        cx.notify();
    }

    fn release(&mut self) {
        self.selecting = None;
        self.from_filler = None;
    }

    fn hover(
        &mut self,
        next: Option<(Side, Position)>,
        point: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let rows = &self.sheet.diff.rows;
        hover::emit(
            cx,
            &mut self.hovered,
            next.filter(|(_, p)| p.line < rows.len()),
            |(side, position)| {
                let row = &rows[position.line];
                SplitDiffEvent::Hovered {
                    side,
                    position,
                    old: row.old,
                    new: row.new,
                    point,
                }
            },
            SplitDiffEvent::HoverEnded,
        );
    }
}

/// The text of a cell as laid out, to find the byte under the pointer.
type Drawn = Option<(usize, TextLayout, Tabs)>;

/// One row of the view: the gutter's strip, then the two columns with a line between them.
fn split_row(
    view: &gpui::Entity<SplitDiff>,
    sheet: &Sheet,
    pairs: &Pairs,
    p: &Palette,
    selection: Option<(Side, Selection)>,
    at: usize,
    targets: &hover::Targets<Side>,
) -> gpui::Stateful<Div> {
    let row = &pairs.rows[at];
    let number = number_width(sheet.digits);
    let mut drawn: [Drawn; 2] = [None, None];
    let [left, right] = Side::BOTH.map(|side| {
        let cell = div().flex();
        let line = row.row(side);
        let cell = match line {
            // No line on this side: the filler, with no number and no text.
            None => cell.bg(hsla(p.diff_filler)),
            Some(i) => {
                let line = &sheet.diff.rows[i];
                let tabs = &sheet.shown[i].1;
                let selected = selection
                    .filter(|(s, _)| *s == side)
                    .and_then(|(_, s)| shown_selection(Some(s), i, line.text.len(), tabs));
                let in_selection = selected.is_some();
                let styled = sheet.styled(p, i, side, selected, pairs.emphasis[i].clone());
                let target = targets.line(side, i, &styled, tabs);
                drawn[side as usize] = Some((i, styled.layout().clone(), tabs.clone()));
                let n = match side {
                    Side::Left => line.old,
                    Side::Right => line.new,
                };
                cell.when_some(row_ground(p, line.kind), |el, bg| el.bg(bg))
                    .child(div().flex_none().w(px(NUMBER_GAP)))
                    .child(number_cell(p, number, n, in_selection))
                    .child(sign_cell(p, line))
                    .child(code_cell(styled).child(target))
            }
        };
        (side, cell)
    });
    let press = |(side, cell): (Side, Div), drawn: &Drawn| {
        let view = view.clone();
        let drawn = drawn.clone();
        cell.on_mouse_down(MouseButton::Left, move |event, window, cx| {
            let line = drawn
                .as_ref()
                .map(|(i, layout, tabs)| position_in(layout, tabs, *i, event.position));
            view.update(cx, |this, cx| this.press(side, at, line, event, window, cx));
        })
    };
    let left = press(left, &drawn[0]);
    let right = press(right, &drawn[1]);
    let view = view.clone();
    div()
        .id(("split-line", at))
        .flex()
        .w_full()
        .h(px(ROW))
        .cursor_text()
        // The drag is taken by the whole row: over the other column, it reaches the near end of
        // the selected column's line.
        .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            view.update(cx, |this, cx| {
                let Some(side) = this.selecting else {
                    return;
                };
                let head = match &drawn[side as usize] {
                    Some((i, layout, tabs)) => Some(position_in(layout, tabs, *i, event.position)),
                    None => this.beside_filler(side, at, this.anchor(side)),
                };
                if let Some(head) = head {
                    this.drag(side, head, cx);
                }
            });
        })
        .when(sheet.hunks, |el| {
            el.child(band_cell(p, row.hunk, &sheet.viewed))
        })
        .child(split_columns(p, left, right))
}

fn header_row(p: &Palette, hunks: bool, left: SharedString, right: SharedString) -> Div {
    let label = |text| {
        div()
            .flex()
            .items_center()
            .px(px(space::S2))
            .child(div().flex_1().min_w_0().truncate().child(text))
    };
    div()
        .flex()
        .flex_none()
        .w_full()
        .h(px(ROW))
        .border_b_1()
        .border_color(hsla(p.border))
        .font(sans(weight::REGULAR))
        .text_size(px(text::SM))
        .line_height(px(line::tight(text::SM)))
        .text_color(hsla(p.muted))
        // A press on the labels must not focus the diff through its surrounding frame.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .when(hunks, |row| row.child(band_cell(p, None, &[])))
        .child(split_columns(p, label(left), label(right)))
}

impl Render for SplitDiff {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.palette();
        let view = cx.entity();
        let sheet = self.sheet.clone();
        let pairs = self.pairs.clone();
        let blocks = self.blocks.clone();
        let selection = self.selection;
        let targets = hover::Targets::new();
        let listener = targets.listener(view.clone(), Self::hover);
        let list = uniform_list(
            "split-lines",
            self.display_row_count(),
            move |range, _, _| {
                range
                    .map(|at| match blocks.rows.line(at) {
                        Some(line) => {
                            split_row(&view, &sheet, &pairs, &p, selection, line, &targets)
                                .into_any_element()
                        }
                        None => blocks.spacer(at, &p, &sheet),
                    })
                    .collect::<Vec<_>>()
            },
        )
        .when(self.sheet.hunks, |list| {
            let bands = &self.pairs.bands;
            list.with_decoration(self.sheet.gutter(
                |h| self.blocks.rows.band(bands[h].clone()),
                cx.entity().downgrade(),
                Self::mark,
                |hunk| SplitDiffEvent::Comment { hunk },
            ))
        })
        .when(self.display_row_count() != self.row_count(), |list| {
            list.with_decoration(BlockLayer {
                blocks: self.blocks.clone(),
                hunks: self.sheet.hunks,
                split: true,
            })
        })
        .track_scroll(&self.scroll)
        .when_else(
            self.headers.is_some(),
            |list| list.w_full().flex_1().min_h_0(),
            |list| list.size_full(),
        );
        frame(
            &p,
            "split-diff",
            &self.focus,
            self.sheet.hunks || self.display_row_count() != self.row_count(),
        )
        .on_action(cx.listener(Self::copy))
        .on_action(cx.listener(Self::select_all))
        .child(selection_keys(&self.focus))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, _| this.release()),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _, _, _| this.release()),
        )
        .child(listener)
        .when_some(self.headers.clone(), |frame, (left, right)| {
            frame
                .flex()
                .flex_col()
                .child(header_row(&p, self.sheet.hunks, left, right))
        })
        .child(list)
    }
}

/// The left edge of a column, from the list's left edge, for a list `width` wide (for the layout
/// check).
pub fn column_left(width: f32, hunks: bool, side: Side) -> f32 {
    let lead = if hunks { GUTTER } else { 0.0 };
    match side {
        Side::Left => lead,
        Side::Right => lead + (width - lead - DIVIDER) / 2.0 + DIVIDER,
    }
}

/// The left edge of the code in a column, from the column's left edge (for the layout check).
pub fn code_left(digits: usize) -> f32 {
    NUMBER_GAP + number_width(digits) + SIGN
}
