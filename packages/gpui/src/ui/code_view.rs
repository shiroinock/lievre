//! CodeView (hunk-review#1 L0): the whole text of a file, read-only. A line-number gutter, mono
//! lines on the 24px grid, syntax colors (core::syntax), selecting with the pointer and copying
//! it, and an event with the line and column the pointer pressed. Every line is kept; only the
//! lines in view are drawn (uniform_list), so a 9000-line file opens as fast as a short one.
use std::ops::Range;
use std::sync::Arc;

use gpui::{
    App, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, HighlightStyle,
    InteractiveElement, IntoElement, KeyBinding, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Pixels, Point, Render, ScrollStrategy, SharedString, Stateful,
    Styled, StyledText, TextLayout, UniformListScrollHandle, Window, actions, div, px,
    uniform_list,
};

use super::{ActiveTheme, hover, hsla, mono};
use crate::core::code::{Position, Selection, Tabs, runs};
use crate::core::color::Color;
use crate::core::line;
use crate::core::syntax::{self, Span, Syntax};
use crate::tokens::{Palette, radius, text, weight};

/// Row height: the mono face at 14.4px on a 24px line (DESIGN.md「等幅に切り替える」).
pub const ROW: f32 = 24.0;
/// The mono face's half-width advance at 14.4px (Lievre Term JP: half an em).
pub const CELL: f32 = text::MONO_MIN / 2.0;
/// Space between the numbers and the code.
pub const NUMBER_GAP: f32 = 12.0;

/// The key context CodeView's bindings live in.
pub const CONTEXT: &str = "LievreCodeView";

actions!(lievre_code_view, [Copy, SelectAll]);

/// Binds CodeView's keys (copy and select all). Call once at startup, as `load_fonts`.
pub fn init(cx: &mut App) {
    let (copy, all) = if cfg!(target_os = "macos") {
        ("cmd-c", "cmd-a")
    } else {
        ("ctrl-c", "ctrl-a")
    };
    cx.bind_keys([
        KeyBinding::new(copy, Copy, Some(CONTEXT)),
        KeyBinding::new(all, SelectAll, Some(CONTEXT)),
    ]);
}

/// What CodeView tells its owner.
#[derive(Clone, Debug, PartialEq)]
pub enum CodeViewEvent {
    /// The pointer pressed the text at `position` (the line and the byte in it), with
    /// `modifiers` held (⌘ / Ctrl + click is how hunk-review jumps to a definition).
    Pressed {
        position: Position,
        modifiers: Modifiers,
    },
    /** ポインタの下の文字が変わった。位置は行とバイト、点は窓の座標。 */
    Hovered {
        position: Position,
        point: Point<Pixels>,
    },
    /** ポインタが文字から外れたか、押下やスクロールで hover が終わった。 */
    HoverEnded,
}

pub struct CodeView {
    /// The source lines (what the owner and the clipboard get).
    lines: Arc<Vec<SharedString>>,
    /// The lines as drawn (tabs as spaces), with the map back to the source bytes.
    shown: Arc<Vec<(SharedString, Tabs)>>,
    /// The syntax colors, in the drawn lines' bytes.
    spans: Arc<Vec<Vec<Span>>>,
    selection: Option<Selection>,
    /// The pointer is held down and moving extends the selection.
    selecting: bool,
    hovered: Option<Position>,
    focus: FocusHandle,
    pub scroll: UniformListScrollHandle,
}

impl EventEmitter<CodeViewEvent> for CodeView {}

/// A view whose lines are pressed and dragged over to select (CodeView, UnifiedDiff): what
/// [`line_row`] calls back.
pub(crate) trait Selecting: 'static + Sized {
    fn press(
        &mut self,
        at: Position,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    );
    fn drag(&mut self, at: Position, cx: &mut Context<Self>);
    fn selecting(&self) -> bool;
}

/// One row of selectable text, 24px high: pressing it starts a selection at the source byte
/// under the pointer and moving with the button held extends it. The caller adds the children
/// (the gutter and the text drawn with `layout`).
pub(crate) fn line_row<V: Selecting>(
    view: Entity<V>,
    id: &'static str,
    i: usize,
    layout: TextLayout,
    tabs: Tabs,
) -> Stateful<Div> {
    let (down, moved) = (view.clone(), view);
    let (layout_down, layout_moved) = (layout.clone(), layout);
    let (tabs_down, tabs_moved) = (tabs.clone(), tabs);
    div()
        .id((id, i))
        .flex()
        .w_full()
        .h(px(ROW))
        .cursor_text()
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            let at = position_in(&layout_down, &tabs_down, i, event.position);
            down.update(cx, |this, cx| this.press(at, event, window, cx));
        })
        .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            let at = position_in(&layout_moved, &tabs_moved, i, event.position);
            moved.update(cx, |this, cx| {
                if this.selecting() {
                    this.drag(at, cx);
                }
            });
        })
}

/// The selection as bytes of the drawn line `i` (tabs as spaces), for a source line `len` bytes long.
pub(crate) fn shown_selection(
    selection: Option<Selection>,
    i: usize,
    len: usize,
    tabs: &Tabs,
) -> Option<Range<usize>> {
    selection
        .and_then(|s| s.range_in(i, len))
        .map(|r| tabs.shown(r.start)..tabs.shown(r.end))
}

impl Focusable for CodeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl CodeView {
    /// The whole of `source`, colored with `syntax` when given.
    pub fn new(source: &str, syntax: Option<&Syntax>, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            lines: Arc::default(),
            shown: Arc::default(),
            spans: Arc::default(),
            selection: None,
            selecting: false,
            hovered: None,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
        };
        view.set_text(source, syntax, cx);
        view
    }

    /// Replaces the text (the selection is dropped). Coloring runs here, on the caller's thread:
    /// about 80 ms for 9000 lines of TypeScript. For a much larger file, pass `None` and color
    /// it off the UI thread with [`Syntax::highlight`], then hand the result to [`Self::set_spans`].
    pub fn set_text(&mut self, source: &str, syntax: Option<&Syntax>, cx: &mut Context<Self>) {
        self.hover(None, Point::default(), cx);
        self.lines = Arc::new(
            syntax::lines(source)
                .map(|l| SharedString::from(l.to_string()))
                .collect(),
        );
        self.shown = Arc::new(
            self.lines
                .iter()
                .map(|l| {
                    let (text, tabs) = Tabs::expand(l);
                    (SharedString::from(text), tabs)
                })
                .collect(),
        );
        self.selection = None;
        self.set_spans(syntax.map(|s| s.highlight(source)).unwrap_or_default(), cx);
    }

    /// Sets the syntax colors (from [`Syntax::highlight`] on the same text), as bytes of each
    /// source line. An empty list draws the text in one color.
    pub fn set_spans(&mut self, spans: Vec<Vec<Span>>, cx: &mut Context<Self>) {
        let shown = &self.shown;
        self.spans = Arc::new(
            spans
                .into_iter()
                .enumerate()
                .map(|(i, line)| match shown.get(i) {
                    Some((_, tabs)) if tabs != &Tabs::default() => line
                        .into_iter()
                        .map(|s| Span {
                            range: tabs.shown(s.range.start)..tabs.shown(s.range.end),
                            token: s.token,
                        })
                        .collect(),
                    _ => line,
                })
                .collect(),
        );
        cx.notify();
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn line(&self, line: usize) -> Option<&str> {
        self.lines.get(line).map(|l| l.as_ref())
    }

    pub fn selection(&self) -> Option<Selection> {
        self.selection
    }

    pub fn select(&mut self, selection: Option<Selection>, cx: &mut Context<Self>) {
        self.selection = selection;
        cx.notify();
    }

    /// The selected text, or `None` when nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        self.selection
            .filter(|s| !s.is_empty())
            .map(|s| s.text(&self.lines))
    }

    /// Scrolls so `line` (from 0) is at the top, as a jump to a definition would.
    pub fn scroll_to_line(&self, line: usize, cx: &mut Context<Self>) {
        self.scroll.scroll_to_item_strict(
            line.min(self.lines.len().saturating_sub(1)),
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
        let last = self.lines.len().saturating_sub(1);
        let end = Position::new(last, self.lines.get(last).map_or(0, |l| l.len()));
        self.select(
            Some(Selection {
                anchor: Position::default(),
                head: end,
            }),
            cx,
        );
    }

    fn number_width(&self) -> f32 {
        gutter_width(self.lines.len())
    }

    fn hover(
        &mut self,
        next: Option<((), Position)>,
        point: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        hover::emit(
            cx,
            &mut self.hovered,
            next.map(|(_, p)| p).filter(|p| p.line < self.lines.len()),
            |position| CodeViewEvent::Hovered { position, point },
            CodeViewEvent::HoverEnded,
        );
    }
}

impl Selecting for CodeView {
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
        cx.emit(CodeViewEvent::Pressed {
            position: at,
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

/// The width of the number gutter for `lines` lines: the gap on its left, the widest line number
/// (at least 3 digits) and the gap before the code.
pub fn gutter_width(lines: usize) -> f32 {
    let digits = lines.max(1).ilog10() as f32 + 1.0;
    NUMBER_GAP + digits.max(3.0) * CELL + NUMBER_GAP
}

/// The highlights of one line: syntax colors, the word emphasis's ground (`emphasis`: the bytes
/// and the color) and the selection's ground, which is drawn over the emphasis.
pub(crate) fn highlights(
    p: &Palette,
    text: &str,
    spans: &[Span],
    selected: Option<Range<usize>>,
    emphasis: Option<(Range<usize>, Color)>,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let (emphasis, ground) = emphasis.map_or((None, None), |(r, c)| (Some(r), Some(c)));
    runs(text, spans, selected, emphasis)
        .into_iter()
        .map(|run| {
            let background = if run.selected {
                Some(p.selected)
            } else if run.emphasized {
                ground
            } else {
                None
            };
            (
                run.range,
                HighlightStyle {
                    color: run.token.map(|t| hsla(t.color(p))),
                    background_color: background.map(hsla),
                    ..Default::default()
                },
            )
        })
        .collect()
}

/// The source position under the pointer, in a line drawn with `layout`. Left of the text (the
/// gutter) is column 0; right of it is the end of the line.
pub(crate) fn position_in(
    layout: &TextLayout,
    tabs: &Tabs,
    line: usize,
    point: Point<Pixels>,
) -> Position {
    let shown = layout.index_for_position(point).unwrap_or_else(|i| i);
    Position::new(line, tabs.source(shown))
}

impl Render for CodeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.palette();
        let view = cx.entity();
        let lines = self.lines.clone();
        let shown = self.shown.clone();
        let spans = self.spans.clone();
        let selection = self.selection;
        let number_width = self.number_width();
        let targets = hover::Targets::new();
        let listener = targets.listener(view.clone(), Self::hover);
        let list = uniform_list("code-lines", lines.len(), move |range, _, _| {
            range
                .map(|i| {
                    let (text, tabs) = &shown[i];
                    let selected = shown_selection(selection, i, lines[i].len(), tabs);
                    let in_selection = selected.is_some();
                    let styled = StyledText::new(text.clone()).with_highlights(highlights(
                        &p,
                        text,
                        spans.get(i).map_or(&[][..], |s| s),
                        selected,
                        None,
                    ));
                    line_row(
                        view.clone(),
                        "code-line",
                        i,
                        styled.layout().clone(),
                        tabs.clone(),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(number_width))
                            .pr(px(NUMBER_GAP))
                            .flex()
                            .justify_end()
                            // On a selected line the number is muted: subtle is under 4.5:1
                            // on selected in Paper (hunk-review#1「外観」).
                            .text_color(hsla(if in_selection { p.muted } else { p.subtle }))
                            .child(SharedString::from((i + 1).to_string())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(targets.line((), i, &styled, tabs))
                            .child(styled),
                    )
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .id("code-view")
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
            .child(listener)
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_is_the_mono_line() {
        assert_eq!(line::body(text::MONO_MIN), ROW);
    }
}
