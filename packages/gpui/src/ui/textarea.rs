//! 複数行の入力欄。折り返しは GPUI の ICU に従う（lievre 独自の禁則補正は行わない）。

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::prelude::FluentBuilder;
use gpui::{
    Action, App, AvailableSpace, Bounds, ClipboardItem, ContentMask, Context, DispatchPhase,
    Element, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, KeyBinding,
    KeyBindingContextPredicate, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement, Pixels, Point, Render, Role, ScrollEvent, SharedString,
    StatefulInteractiveElement, Style, Styled, TextAlign, TextRun, UTF16Selection, UnderlineStyle,
    Window, WrappedLine, div, fill, point, px, relative, size,
};

use super::{ActiveTheme, hsla, sans};
use crate::core::{
    color::contrast,
    line,
    textarea::{Buffer, Unit, from_utf16},
};
use crate::tokens::{Palette, radius, space, text, weight};

const CONTEXT: &str = "LievreTextarea";
fn row_height() -> Pixels {
    px(line::body(text::MD))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Edit {
    Move(Unit, bool, bool),
    Vertical(Direction, bool),
    Edge(bool, bool),
    Delete(Unit, bool),
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Newline,
    Submit,
    #[default]
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Direction {
    Up,
    Down,
}

#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = lievre_textarea, no_json)]
struct Command(Edit);

/// 起動時に一度呼び、入力欄のキーを割り当てる。
pub fn init(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    let primary = if mac { "cmd" } else { "ctrl" };
    let context = Rc::new(KeyBindingContextPredicate::parse(CONTEXT).unwrap());
    let mut keys = Vec::new();
    let mut bind = |key: &str, edit| {
        keys.push(
            KeyBinding::load(
                key,
                Box::new(Command(edit)),
                Some(context.clone()),
                false,
                None,
                cx,
            )
            .expect("Textarea のキー割り当てが不正"),
        );
    };
    for (key, edit) in [
        ("a", Edit::SelectAll),
        ("c", Edit::Copy),
        ("x", Edit::Cut),
        ("v", Edit::Paste),
        ("z", Edit::Undo),
        ("shift-z", Edit::Redo),
        ("enter", Edit::Submit),
    ] {
        bind(&format!("{primary}-{key}"), edit);
    }
    if !mac {
        bind("ctrl-y", Edit::Redo);
        bind("ctrl-backspace", Edit::Delete(Unit::Word, false));
        bind("ctrl-delete", Edit::Delete(Unit::Word, true));
    }
    bind("enter", Edit::Newline);
    bind("escape", Edit::Cancel);
    for (key, forward) in [("backspace", false), ("delete", true)] {
        bind(key, Edit::Delete(Unit::Grapheme, forward));
        bind(&format!("alt-{key}"), Edit::Delete(Unit::Word, forward));
        if mac {
            bind(&format!("cmd-{key}"), Edit::Delete(Unit::Line, forward));
        }
    }
    for extend in [false, true] {
        let prefix = if extend { "shift-" } else { "" };
        for (key, forward, edge) in [("left", false, "home"), ("right", true, "end")] {
            bind(
                &format!("{prefix}{key}"),
                Edit::Move(Unit::Grapheme, forward, extend),
            );
            bind(
                &format!("{prefix}alt-{key}"),
                Edit::Move(Unit::Word, forward, extend),
            );
            bind(&format!("{prefix}{edge}"), Edit::Edge(forward, extend));
            if mac {
                bind(&format!("{prefix}cmd-{key}"), Edit::Edge(forward, extend));
                bind(
                    &format!("{prefix}cmd-{edge}"),
                    Edit::Move(Unit::Document, forward, extend),
                );
            } else {
                bind(
                    &format!("{prefix}ctrl-{key}"),
                    Edit::Move(Unit::Word, forward, extend),
                );
                bind(
                    &format!("{prefix}ctrl-{edge}"),
                    Edit::Move(Unit::Document, forward, extend),
                );
            }
        }
        for (key, forward, direction) in [
            ("up", false, Direction::Up),
            ("down", true, Direction::Down),
        ] {
            bind(&format!("{prefix}{key}"), Edit::Vertical(direction, extend));
            bind(
                &format!("{prefix}alt-{key}"),
                Edit::Move(Unit::Line, forward, extend),
            );
            bind(
                &format!("{prefix}{primary}-{key}"),
                Edit::Move(
                    if mac { Unit::Document } else { Unit::Line },
                    forward,
                    extend,
                ),
            );
        }
    }
    cx.bind_keys(keys);
}

/// 入力欄を使う側に伝えるイベント。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextareaEvent {
    /// ⌘Enter（macOS）または Ctrl+Enter。
    Submit,
    /// Esc。
    Cancel,
    /// 確定した本文の変更。IME の変換途中は含まない。
    Changed,
}

/// 複数行のテキスト欄。内容で伸び、上限の行数を超えると中だけがスクロールする。
pub struct Textarea {
    aria_label: SharedString,
    placeholder: SharedString,
    min_lines: usize,
    max_lines: usize,
    disabled: bool,
    focus: FocusHandle,
    buffer: Buffer,
    scroll: Pixels,
    reveal_caret: bool,
    /// 折り返し境界で、同じバイト位置を前の行の末尾として表示する。
    upstream: bool,
    preferred_x: Option<Pixels>,
    drag: Option<Drag>,
    geometry: Option<Geometry>,
    geometry_dirty: bool,
}

enum Drag {
    Character,
    Word(Range<usize>),
    Line(Range<usize>),
}

impl EventEmitter<TextareaEvent> for Textarea {}

impl Focusable for Textarea {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Textarea {
    /// 読み上げに使う空でない名前を渡す。名前は画面には表示しない。
    pub fn new(aria_label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let aria_label = aria_label.into();
        assert!(
            !aria_label.trim().is_empty(),
            "Textarea には読み上げの名前（aria_label）が要る"
        );
        Self {
            aria_label,
            placeholder: "".into(),
            min_lines: 4,
            max_lines: 12,
            disabled: false,
            focus: cx.focus_handle().tab_stop(true),
            buffer: Buffer::default(),
            scroll: Pixels::ZERO,
            reveal_caret: false,
            upstream: false,
            preferred_x: None,
            drag: None,
            geometry: None,
            geometry_dirty: false,
        }
    }

    /// 本文が空のときに表示する。
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// 表示する行数の下限。1 行以上とし、上限を超えた場合は上限も引き上げる。
    pub fn min_lines(mut self, rows: usize) -> Self {
        self.min_lines = rows.max(1);
        self.max_lines = self.max_lines.max(self.min_lines);
        self
    }

    /// 表示する行数の上限。1 行以上とし、下限を下回った場合は下限も引き下げる。
    pub fn max_lines(mut self, rows: usize) -> Self {
        self.max_lines = rows.max(1);
        self.min_lines = self.min_lines.min(self.max_lines);
        self
    }

    /// 入力、選択、フォーカスを受けない状態にする。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub(super) fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }

    pub(super) fn is_composing(&self) -> bool {
        self.buffer.marked_range().is_some()
    }

    /// 確定した本文を返す。IME の変換中は変換開始前の本文を返す。
    pub fn text(&self) -> &str {
        self.buffer.committed_text()
    }

    /// 本文を入れ替え、選択、変換、取り消し履歴を初期化する。変換中に呼ぶと、OS の入力側は変換の取り消しを知らない
    /// （固定版の GPUI に取り消しの口がない）ので、呼ぶ側は変換が終わってから呼ぶ。
    pub fn set_text(&mut self, text: impl AsRef<str>, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.buffer.reset(text.as_ref());
        self.drag = None;
        self.after_edit(changed, true, window, cx);
        if !self.focus.is_focused(window) {
            self.scroll = Pixels::ZERO;
            self.reveal_caret = false;
        }
    }

    /// 確定済みの本文に対する選択範囲を UTF-8 のバイト位置で返す。
    pub fn selected_range(&self) -> Range<usize> {
        self.buffer.committed_selection()
    }

    fn reveal_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reveal_caret = true;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn after_edit(
        &mut self,
        changed: bool,
        reflow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.geometry_dirty |= reflow;
        self.upstream = false;
        self.preferred_x = None;
        self.reveal_caret = true;
        window.notify_text_input_changed(&self.focus);
        if changed {
            cx.emit(TextareaEvent::Changed);
        }
        cx.notify();
    }

    fn command(&mut self, Command(edit): &Command, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.buffer.marked_range().is_some() {
            return;
        }
        if !matches!(edit, Edit::Vertical(..)) {
            self.preferred_x = None;
        }
        match *edit {
            Edit::Submit => cx.emit(TextareaEvent::Submit),
            Edit::Cancel => cx.emit(TextareaEvent::Cancel),
            Edit::Move(unit, forward, extend) => {
                self.buffer.shift(unit, forward, extend);
                self.upstream = forward;
                self.reveal_selection(window, cx);
            }
            Edit::Vertical(direction, extend) => {
                self.refresh_geometry(window, cx);
                if let Some(geometry) = &self.geometry {
                    let index = geometry.row_for(self.buffer.caret(), self.upstream);
                    let x = *self
                        .preferred_x
                        .get_or_insert_with(|| geometry.layout.x_for(index, self.buffer.caret()));
                    let target = match direction {
                        Direction::Up => index.checked_sub(1),
                        Direction::Down => {
                            (index + 1 < geometry.layout.rows.len()).then_some(index + 1)
                        }
                    };
                    let (caret, upstream) = target.map_or_else(
                        || match direction {
                            Direction::Up => (0, false),
                            Direction::Down => (self.text().len(), true),
                        },
                        |row| geometry.layout.hit_row(row, x, false),
                    );
                    self.buffer.move_to(self.buffer.grapheme_at(caret), extend);
                    self.upstream = upstream;
                    self.reveal_selection(window, cx);
                }
            }
            Edit::Edge(end, extend) => {
                self.refresh_geometry(window, cx);
                if let Some(geometry) = &self.geometry {
                    let row = geometry.row_for(self.buffer.caret(), self.upstream);
                    let range = &geometry.layout.rows[row].range;
                    let at = if end { range.end } else { range.start };
                    self.buffer.move_to(self.buffer.grapheme_at(at), extend);
                } else {
                    self.buffer.shift(Unit::Line, end, extend);
                }
                self.upstream = end;
                self.reveal_selection(window, cx);
            }
            Edit::SelectAll => {
                self.buffer.select(0, self.text().len());
                self.upstream = true;
                self.reveal_selection(window, cx);
            }
            Edit::Copy | Edit::Cut => {
                let range = self.selected_range();
                if !range.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.text()[range].to_owned()));
                    if *edit == Edit::Cut {
                        self.insert("", window, cx);
                    }
                }
            }
            Edit::Paste => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.insert(&text, window, cx);
                }
            }
            Edit::Delete(unit, forward) => {
                let changed = self.buffer.delete(unit, forward);
                self.after_edit(changed, changed, window, cx);
            }
            Edit::Undo | Edit::Redo => {
                let changed = if *edit == Edit::Undo {
                    self.buffer.undo()
                } else {
                    self.buffer.redo()
                };
                self.after_edit(changed, changed, window, cx);
            }
            Edit::Newline => self.insert("\n", window, cx),
        }
    }

    fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.buffer.replace(None, text);
        self.after_edit(changed, changed, window, cx);
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        window.request_virtual_keyboard();
        if self.buffer.marked_range().is_some() {
            self.unmark_text(window, cx);
        }
        self.refresh_geometry(window, cx);
        let Some(geometry) = &self.geometry else {
            return;
        };
        let (index, upstream) = geometry.hit(event.position, event.click_count >= 2);
        let index = self.buffer.grapheme_at(index);
        let drag = match event.click_count {
            0 | 1 => Drag::Character,
            2 => Drag::Word(self.buffer.word_at(index)),
            _ => Drag::Line(self.buffer.line_at(index)),
        };
        if let Drag::Word(range) | Drag::Line(range) = &drag {
            self.buffer.select(range.start, range.end);
            self.upstream = true;
        } else {
            self.buffer.move_to(index, event.modifiers.shift);
            self.upstream = upstream;
        }
        self.drag = Some(drag);
        self.preferred_x = None;
        self.reveal_selection(window, cx);
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            return;
        }
        self.refresh_geometry(window, cx);
        let (Some(drag), Some(geometry)) = (&self.drag, &self.geometry) else {
            return;
        };
        let (index, upstream) = geometry.hit(event.position, !matches!(drag, Drag::Character));
        let index = self.buffer.grapheme_at(index);
        match drag {
            Drag::Character => {
                self.buffer.move_to(index, true);
                self.upstream = upstream;
            }
            Drag::Word(start) | Drag::Line(start) => {
                let current = if matches!(drag, Drag::Line(_)) {
                    self.buffer.line_at(index)
                } else {
                    self.buffer.word_at(index)
                };
                let before = current.start < start.start;
                if before {
                    self.buffer.select(start.end, current.start);
                } else {
                    self.buffer.select(start.start, current.end);
                }
                self.upstream = !before;
            }
        }
        self.reveal_selection(window, cx);
    }

    fn scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_geometry(window, cx);
        let Some(geometry) = &self.geometry else {
            return;
        };
        let next = (self.scroll - event.delta.pixel_delta(row_height()).y)
            .clamp(Pixels::ZERO, geometry.max_scroll());
        if next != self.scroll {
            self.scroll = next;
            self.reveal_caret = false;
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn visible_content(&self, p: &Palette) -> (SharedString, Vec<TextRun>, bool) {
        let visible_text = self.buffer.text();
        let placeholder = visible_text.is_empty();
        let (content, color) = if placeholder {
            (self.placeholder.clone(), quiet_color(p))
        } else {
            let color = if self.disabled {
                quiet_color(p)
            } else {
                hsla(p.text)
            };
            (SharedString::from(visible_text.to_owned()), color)
        };
        let runs = runs(&content, color, self.buffer.marked_range());
        (content, runs, placeholder)
    }

    fn set_geometry(&mut self, layout: Rc<Layout>, viewport: Bounds<Pixels>, placeholder: bool) {
        let mut geometry = Geometry {
            layout,
            viewport,
            scroll: self.scroll,
            placeholder,
        };
        if self.reveal_caret {
            let caret = row_height() * geometry.row_for(self.buffer.caret(), self.upstream);
            self.scroll = self.scroll.clamp(
                (caret + row_height() - viewport.size.height).min(caret),
                caret,
            );
            self.reveal_caret = false;
        }
        self.scroll = self.scroll.clamp(Pixels::ZERO, geometry.max_scroll());
        geometry.scroll = self.scroll;
        self.geometry = Some(geometry);
        self.geometry_dirty = false;
    }

    fn refresh_geometry(&mut self, window: &Window, cx: &App) {
        if self.geometry_dirty
            && let Some(previous) = &self.geometry
        {
            // 描画前にキーや IME から位置を聞かれたら、直近の欄の幅で本文を組み直す。
            let viewport = previous.viewport;
            let (content, runs, placeholder) = self.visible_content(cx.palette());
            let layout = Rc::new(Layout::shape(
                content,
                &runs,
                Some(viewport.size.width),
                window,
            ));
            self.set_geometry(layout, viewport, placeholder);
        }
    }
}

struct DisabledText {
    label: SharedString,
    value: SharedString,
    placeholder: SharedString,
}

impl DisabledText {
    fn write(&self, node: &mut gpui::accesskit::Node) {
        node.set_label(self.label.to_string());
        node.set_value(self.value.to_string());
        node.set_placeholder(self.placeholder.to_string());
        node.set_disabled();
    }
}

impl Render for Textarea {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.palette();
        let compact = cx.theme().density.control_height < 40.0;
        let pad_x = if compact { space::S2 } else { space::S3 };
        // React の自動で伸びる欄と同じく、枠の幅と合わせて 4px の格子に乗せる。
        let pad_y = if compact { space::S1 } else { space::S2 } + 1.0;
        let focus = hsla(p.focus);
        let (content, runs, placeholder) = self.visible_content(&p);
        let element = TextSurface {
            view: cx.entity(),
            runs,
            content,
            placeholder,
            min_lines: self.min_lines,
            max_lines: self.max_lines,
            disabled_text: self.disabled.then(|| DisabledText {
                label: self.aria_label.clone(),
                value: self.text().to_owned().into(),
                placeholder: self.placeholder.clone(),
            }),
        };
        let field = div()
            .id(("lievre-textarea", cx.entity_id()))
            .min_w_0()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .p(px(2.0))
            .m(px(-4.0))
            .border_2()
            .border_color(gpui::transparent_black())
            .rounded(px(radius::SM + 4.0))
            .on_scroll(cx.listener(Self::scroll))
            .when(self.disabled, |area| {
                area.cursor(gpui::CursorStyle::OperationNotAllowed)
            })
            .when(!self.disabled, |area| {
                area.role(Role::MultilineTextInput)
                    .aria_label(self.aria_label.clone())
                    .aria_value(self.text().to_owned())
                    .aria_placeholder(self.placeholder.clone())
                    .track_focus(&self.focus)
                    .focus_visible(move |s| s.border_color(focus))
                    .key_context(CONTEXT)
                    .cursor_text()
                    .on_action(cx.listener(Self::command))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.drag = None),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.drag = None),
                    )
            })
            .child(
                div()
                    .bg(hsla(p.surface_raised))
                    .border_1()
                    .border_color(hsla(p.border_strong))
                    .rounded(px(radius::SM))
                    .px(px(pad_x))
                    .py(px(pad_y))
                    .child(element),
            );
        div().w_full().min_w_0().flex().flex_col().child(field)
    }
}

fn quiet_color(p: &Palette) -> gpui::Hsla {
    hsla(
        [p.subtle, p.muted, p.text]
            .into_iter()
            .find(|&color| contrast(color, p.surface_raised) >= 4.5)
            .unwrap_or(p.text),
    )
}

fn runs(content: &str, color: gpui::Hsla, marked: Option<Range<usize>>) -> Vec<TextRun> {
    let font = sans(weight::REGULAR);
    let punctuation = crate::core::kinsoku::trim_pairs(content);
    let halt = super::sans_halt(weight::REGULAR);
    let mut ends = vec![0, content.len()];
    for range in punctuation.iter().chain(&marked) {
        ends.extend([range.start, range.end]);
    }
    ends.sort_unstable();
    ends.dedup();
    let mut punctuation = punctuation.into_iter().peekable();
    ends.windows(2)
        .map(|pair| {
            let [start, end] = [pair[0], pair[1]];
            while punctuation.peek().is_some_and(|range| range.end <= start) {
                punctuation.next();
            }
            TextRun {
                len: end - start,
                font: if punctuation
                    .peek()
                    .is_some_and(|range| range.contains(&start))
                {
                    halt.clone()
                } else {
                    font.clone()
                },
                color,
                background_color: None,
                underline: marked
                    .as_ref()
                    .filter(|range| range.contains(&start))
                    .map(|_| UnderlineStyle {
                        color: Some(color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                strikethrough: None,
            }
        })
        .collect()
}

/// 描画、マウス、IME が同じ折り返し位置を使うための、画面上の行。
struct Row {
    line: usize,
    range: Range<usize>,
    line_start: usize,
    start_x: Pixels,
    end_x: Pixels,
    newline: bool,
}

struct Layout {
    lines: Vec<WrappedLine>,
    rows: Vec<Row>,
    line_rows: Vec<usize>,
}

impl Layout {
    fn shape(
        content: SharedString,
        runs: &[TextRun],
        width: Option<Pixels>,
        window: &Window,
    ) -> Self {
        let lines: Vec<_> = window
            .text_system()
            .shape_text(content, px(text::MD), runs, width, None)
            .expect("Textarea の文字を組版できない")
            .into_iter()
            .collect();
        let mut rows = Vec::new();
        let mut line_rows = Vec::with_capacity(lines.len());
        let mut line_start = 0;
        for (i, line) in lines.iter().enumerate() {
            line_rows.push(rows.len());
            let mut start = 0;
            let mut start_x = Pixels::ZERO;
            for (end, end_x) in line
                .wrap_boundaries()
                .iter()
                .map(|boundary| {
                    let glyph = &line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix];
                    (glyph.index, glyph.position.x)
                })
                .chain([(line.len(), line.unwrapped_layout.width)])
            {
                // 右から左に組む文字では、描画順の境界が前のバイトに戻ることがある。
                let end = end.max(start);
                rows.push(Row {
                    line: i,
                    range: line_start + start..line_start + end,
                    line_start,
                    start_x,
                    end_x,
                    newline: false,
                });
                start = end;
                start_x = end_x;
            }
            rows.last_mut().unwrap().newline = i + 1 < lines.len();
            line_start += line.len() + 1;
        }
        Self {
            lines,
            rows,
            line_rows,
        }
    }

    fn x_for(&self, row: usize, index: usize) -> Pixels {
        let row = &self.rows[row];
        self.lines[row.line]
            .unwrapped_layout
            .x_for_index(index.clamp(row.range.start, row.range.end) - row.line_start)
            - row.start_x
    }

    fn hit_row(&self, row: usize, x: Pixels, character: bool) -> (usize, bool) {
        let item = &self.rows[row];
        let line = &self.lines[item.line];
        let index = if x <= Pixels::ZERO {
            item.range.start
        } else if !character && x >= item.end_x - item.start_x {
            item.range.end
        } else {
            let x = x + item.start_x;
            let offset = if character {
                line.unwrapped_layout
                    .index_for_x(x.min(item.end_x - px(0.01)))
                    .unwrap_or(line.len())
            } else {
                line.unwrapped_layout.closest_index_for_x(x)
            };
            (offset + item.line_start).clamp(item.range.start, item.range.end)
        };
        (index, index == item.range.end)
    }
}

struct Geometry {
    layout: Rc<Layout>,
    viewport: Bounds<Pixels>,
    scroll: Pixels,
    placeholder: bool,
}

impl Geometry {
    fn max_scroll(&self) -> Pixels {
        (row_height() * self.layout.rows.len() - self.viewport.size.height).max(Pixels::ZERO)
    }

    fn row_for(&self, index: usize, upstream: bool) -> usize {
        if self.placeholder {
            return 0;
        }
        let row = self
            .layout
            .rows
            .partition_point(|row| row.range.start <= index)
            .saturating_sub(1);
        if upstream && row > 0 && self.layout.rows[row - 1].range.end == index {
            row - 1
        } else {
            row
        }
    }

    fn origin(&self) -> Point<Pixels> {
        self.viewport.origin - point(Pixels::ZERO, self.scroll)
    }

    fn hit(&self, position: Point<Pixels>, character: bool) -> (usize, bool) {
        if self.placeholder {
            return (0, false);
        }
        let local = position - self.origin();
        let row = ((local.y / row_height()) as usize).min(self.layout.rows.len() - 1);
        self.layout.hit_row(row, local.x, character)
    }

    fn caret(&self, index: usize, upstream: bool) -> Bounds<Pixels> {
        let row = self.row_for(index, upstream);
        let x = self.layout.x_for(row, index);
        let x = x.clamp(
            Pixels::ZERO,
            (self.viewport.size.width - px(1.0)).max(Pixels::ZERO),
        );
        Bounds::new(
            self.origin() + point(x, row_height() * row),
            size(px(1.0), row_height()),
        )
    }

    fn fragments(&self, range: Range<usize>) -> impl Iterator<Item = Bounds<Pixels>> + '_ {
        let first = self.row_for(range.start, false);
        self.layout.rows[first..]
            .iter()
            .enumerate()
            .take_while(move |(_, row)| row.range.start < range.end)
            .filter_map(move |(i, row)| {
                let i = first + i;
                let start = range.start.max(row.range.start);
                let end = range.end.min(row.range.end);
                let newline = row.newline && range.end > row.range.end;
                if start >= end && !newline {
                    return None;
                }
                let left = self.layout.x_for(i, start);
                let mut right = self.layout.x_for(i, end);
                if newline {
                    right += px(space::S1);
                }
                Some(Bounds::new(
                    self.origin() + point(left.min(right), row_height() * i),
                    size((right - left).abs().max(px(1.0)), row_height()),
                ))
            })
    }
}

struct TextSurface {
    view: Entity<Textarea>,
    content: SharedString,
    runs: Vec<TextRun>,
    placeholder: bool,
    min_lines: usize,
    max_lines: usize,
    disabled_text: Option<DisabledText>,
}

type Measured = Rc<RefCell<Option<(Option<Pixels>, Rc<Layout>)>>>;

impl Element for TextSurface {
    type RequestLayoutState = Measured;
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        self.disabled_text.as_ref().map(|_| "disabled-text".into())
    }

    fn a11y_role(&self) -> Option<Role> {
        self.disabled_text
            .as_ref()
            .map(|_| Role::MultilineTextInput)
    }

    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        if let Some(text) = &self.disabled_text {
            text.write(node);
        }
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Measured) {
        let measured: Measured = Rc::default();
        let cache = measured.clone();
        let content = self.content.clone();
        let runs = self.runs.clone();
        let (min, max) = (self.min_lines, self.max_lines);
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        let id = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let mut cache = cache.borrow_mut();
            if cache
                .as_ref()
                .is_none_or(|(previous, _)| *previous != width)
            {
                *cache = Some((
                    width,
                    Rc::new(Layout::shape(content.clone(), &runs, width, window)),
                ));
            }
            let (_, layout) = cache.as_ref().unwrap();
            let natural_width = || {
                layout
                    .lines
                    .iter()
                    .map(|line| line.width())
                    .fold(px(0.0), Pixels::max)
                    .ceil()
            };
            size(
                width.unwrap_or_else(natural_width),
                row_height() * layout.rows.len().clamp(min, max),
            )
        });
        (id, measured)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        measured: &mut Measured,
        window: &mut Window,
        cx: &mut App,
    ) {
        let width = Some(bounds.size.width);
        let layout = match measured.borrow_mut().take() {
            Some((cached_width, layout)) if cached_width == width => layout,
            _ => Rc::new(Layout::shape(
                self.content.clone(),
                &self.runs,
                width,
                window,
            )),
        };
        self.view.update(cx, |view, _| {
            view.set_geometry(layout, bounds, self.placeholder)
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Measured,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let p = *cx.palette();
        let view = self.view.read(cx);
        let Some(geometry) = &view.geometry else {
            return;
        };
        let focus = view.focus.clone();
        let enabled = !view.disabled;
        let focused = enabled && focus.is_focused(window);
        let selection = view.buffer.selected_range();
        let caret = (focused && selection.is_empty())
            .then(|| geometry.caret(view.buffer.caret(), view.upstream));
        let geometry = Geometry {
            layout: geometry.layout.clone(),
            ..*geometry
        };
        if focused {
            window.handle_input(
                &focus,
                ElementInputHandler::new(bounds, self.view.clone()),
                cx,
            );
        }
        if enabled {
            let view = self.view.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && view.read(cx).drag.is_some() {
                    view.update(cx, |view, cx| view.mouse_move(event, window, cx));
                }
            });
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if !selection.is_empty() {
                for fragment in geometry.fragments(selection) {
                    window.paint_quad(fill(fragment, hsla(p.selected)));
                }
            }
            let first_row = (geometry.scroll / row_height()) as usize;
            let first_line =
                geometry.layout.rows[first_row.min(geometry.layout.rows.len() - 1)].line;
            for (i, line) in geometry.layout.lines.iter().enumerate().skip(first_line) {
                let origin = geometry.origin()
                    + point(Pixels::ZERO, row_height() * geometry.layout.line_rows[i]);
                if origin.y >= bounds.bottom() {
                    break;
                }
                let _ = line.paint(origin, row_height(), TextAlign::Left, None, window, cx);
            }
            if let Some(caret) = caret {
                window.paint_quad(fill(caret, hsla(p.text)));
            }
        });
    }
}

impl EntityInputHandler for Textarea {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = from_utf16(self.buffer.text(), range);
        *adjusted = Some(self.buffer.to_utf16(range.clone()));
        Some(self.buffer.text()[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        ignore_disabled: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        (!self.disabled || ignore_disabled).then(|| UTF16Selection {
            range: self.buffer.to_utf16(self.buffer.selected_range()),
            reversed: self.buffer.selection_reversed(),
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.disabled {
            let range = from_utf16(self.buffer.text(), range);
            self.buffer.select(range.start, range.end);
            self.upstream = false;
            self.preferred_x = None;
            self.reveal_selection(window, cx);
        }
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text().encode_utf16().count())
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        !self.disabled
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer
            .marked_range()
            .map(|range| self.buffer.to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let marked = self.buffer.marked_range().is_some();
        let changed = self.buffer.unmark();
        self.after_edit(changed, marked, window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.disabled {
            let changed = self.buffer.replace(range, text);
            self.after_edit(changed, true, window, cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.disabled {
            let changed = self.buffer.mark(range, text, selected);
            self.after_edit(changed, true, window, cx);
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.refresh_geometry(window, cx);
        let geometry = self.geometry.as_ref()?;
        let range = from_utf16(self.buffer.text(), range);
        let caret = geometry.caret(
            range.start,
            range.start == self.buffer.caret() && self.upstream,
        );
        let mut bounds = geometry.fragments(range).next().unwrap_or(caret);
        // 変換範囲が表示領域をはみ出しても候補の窓を欄の近くに置く。
        bounds.origin.y = bounds.origin.y.clamp(
            geometry.viewport.origin.y,
            (geometry.viewport.bottom() - bounds.size.height).max(geometry.viewport.origin.y),
        );
        Some(bounds)
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.refresh_geometry(window, cx);
        self.geometry
            .as_ref()
            .map(|geometry| {
                geometry
                    .fragments(from_utf16(self.buffer.text(), range))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        self.refresh_geometry(window, cx);
        let geometry = self.geometry.as_ref()?;
        geometry.viewport.contains(&point).then(|| {
            let (index, _) = geometry.hit(point, false);
            self.buffer.to_utf16(index..index).start
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::SCHEMES;

    #[test]
    fn disabled_field_exposes_native_accessibility_state_and_caller_text() {
        let mut node = gpui::accesskit::Node::new(Role::MultilineTextInput);
        DisabledText {
            label: "Comment".into(),
            value: "Saved".into(),
            placeholder: "Write here".into(),
        }
        .write(&mut node);
        assert!(node.is_disabled());
        assert_eq!(node.label(), Some("Comment"));
        assert_eq!(node.value(), Some("Saved"));
        assert_eq!(node.placeholder(), Some("Write here"));
    }

    #[test]
    fn textarea_colors_have_contrast() {
        for scheme in SCHEMES {
            for p in [&scheme.paper, &scheme.ink] {
                assert!(
                    [p.subtle, p.muted]
                        .into_iter()
                        .any(|color| contrast(color, p.surface_raised) >= 4.5)
                );
                assert!(contrast(p.text, p.selected) >= 4.5);
                assert!(contrast(p.border_strong, p.surface_raised) >= 3.0);
                assert!(contrast(p.focus, p.surface_raised) >= 3.0);
            }
        }
    }
}
