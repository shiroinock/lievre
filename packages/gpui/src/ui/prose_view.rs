//! Markdown の本文を読み、元のバイト範囲を選ぶための部品。
use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use gpui::{
    App, AvailableSpace, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, DispatchPhase,
    Element, ElementId, EventEmitter, FocusHandle, Focusable, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, InteractiveElement, IntoElement, KeyBinding,
    LayoutId, ListAlignment, ListState, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, Render, ShapedLine, SharedString, Style, Styled, Task, TextAlign,
    TextRun, UnderlineStyle, Window, WrappedLine, actions, canvas, div, fill, list, point, px,
    relative, size,
};

use super::{ActiveTheme, hsla, mono, sans, sans_halt};
use crate::{
    core::{
        kinsoku, line,
        prose::{self, Block, BlockMark, Kind, Position},
        textarea::word_at,
    },
    tokens::{radius, space, text, weight},
};

pub use crate::core::prose::ProseMark;

const CONTEXT: &str = "LievreProseView";
const PADDING: f32 = space::S6;
const MARK_SLOTS: usize = 3;
const MARK_GUTTER: f32 = MARK_SLOTS as f32 * (text::XS + space::S3);

actions!(lievre_prose_view, [Copy, SelectAll]);

/// 起動時に一度呼び、コピーと全選択のキーを割り当てる。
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

/// 本文の選択と、余白に出した範囲の印の操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProseViewEvent {
    /// 選択を確定した。範囲は元の Markdown の UTF-8 バイト。
    Selected { range: Range<usize> },
    /// 確定していた選択を解除した。
    Cleared,
    /// 本文の印か余白の番号を押した。
    MarkClicked { id: u64 },
}

type Visible = Rc<RefCell<Vec<VisibleBlock>>>;

#[derive(Clone, Copy)]
struct Drag {
    anchor: Position,
    mark: Option<u64>,
    pointer: Point<Pixels>,
    had_selection: bool,
}

/// 折り返す本文と範囲の印。高さは GPUI の可変高リストが測って控える。
pub struct ProseView {
    id: ElementId,
    source: SharedString,
    blocks: Rc<[Block]>,
    marks: Rc<[Vec<BlockMark>]>,
    active_mark: Option<u64>,
    selection: Option<Range<usize>>,
    drag: Option<Drag>,
    autoscroll: Option<Task<()>>,
    pressed_mark: Option<u64>,
    visible: Visible,
    list: ListState,
    body_size: Option<f32>,
    focus: FocusHandle,
}

impl EventEmitter<ProseViewEvent> for ProseView {}

impl Focusable for ProseView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ProseView {
    /// 元の Markdown を渡して Entity を作る。選択とコピーはこの本文を参照する。
    pub fn new(id: impl Into<ElementId>, source: SharedString, cx: &mut Context<Self>) -> Self {
        let blocks = prose::parse(&source);
        Self {
            id: id.into(),
            list: ListState::new(blocks.len(), ListAlignment::Top, px(space::S12)),
            marks: vec![Vec::new(); blocks.len()].into(),
            blocks: blocks.into(),
            source,
            active_mark: None,
            selection: None,
            drag: None,
            autoscroll: None,
            pressed_mark: None,
            visible: Visible::default(),
            body_size: None,
            focus: cx.focus_handle(),
        }
    }

    /// 本文に付ける範囲の印を渡す。
    pub fn marks(mut self, marks: Vec<ProseMark>) -> Self {
        self.replace_marks(&marks);
        self
    }

    /// 強調する印の ID を渡す。
    pub fn active_mark(mut self, id: Option<u64>) -> Self {
        self.active_mark = id;
        self
    }

    /// 印を入れ替える。本文と選択はそのまま保つ。
    pub fn set_marks(&mut self, marks: Vec<ProseMark>, cx: &mut Context<Self>) {
        self.replace_marks(&marks);
        self.pressed_mark = None;
        if let Some(drag) = &mut self.drag {
            drag.mark = None;
        }
        cx.notify();
    }

    /// 強調する印を切り替える。
    pub fn set_active_mark(&mut self, id: Option<u64>, cx: &mut Context<Self>) {
        if self.active_mark != id {
            self.active_mark = id;
            cx.notify();
        }
    }

    /// 元の Markdown の UTF-8 バイト範囲を返す。
    pub fn selected_range(&self) -> Option<Range<usize>> {
        self.selection.clone()
    }

    fn replace_marks(&mut self, marks: &[ProseMark]) {
        self.marks = prose::marks_by_block(&self.blocks, marks).into();
    }

    fn select(&mut self, selection: Option<Range<usize>>, cx: &mut Context<Self>) {
        if self.selection != selection {
            self.selection = selection;
            cx.notify();
        }
    }

    fn emit_selection(&self, had_selection: bool, cx: &mut Context<Self>) {
        if let Some(range) = self.selected_range() {
            cx.emit(ProseViewEvent::Selected { range });
        } else if had_selection {
            cx.emit(ProseViewEvent::Cleared);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.selected_range() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.source[range].to_owned()));
        }
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.drag = None;
        self.autoscroll = None;
        self.pressed_mark = None;
        // 表示する段落がなくても、空白や改行を元の本文から選ぶ。
        self.select(
            (!self.source.is_empty()).then_some(0..self.source.len()),
            cx,
        );
        self.emit_selection(false, cx);
    }

    fn number_at(&self, at: Point<Pixels>) -> Option<u64> {
        self.visible
            .borrow()
            .iter()
            .flat_map(|block| &block.numbers)
            .find(|number| number.bounds.contains(&at))
            .map(|number| number.id)
    }

    fn text_mark_at(&self, at: Point<Pixels>) -> Option<u64> {
        let visible = self.visible.borrow();
        let block = block_at(&visible, at)?;
        let byte = block.character_at(at)?;
        self.marks[block.index]
            .iter()
            .rev()
            .filter(|mark| mark.range.contains(&byte))
            .max_by_key(|mark| self.active_mark == Some(mark.id))
            .map(|mark| mark.id)
    }

    fn position_at(&self, at: Point<Pixels>, character: bool) -> Option<Position> {
        let visible = self.visible.borrow();
        let block = block_at(&visible, at)?;
        let offset = at - block.origin;
        Some(Position {
            block: block.index,
            byte: if character {
                block.character_at(at)?
            } else {
                block.layout.hit(offset, block.row_height)
            },
        })
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.drag = None;
        self.autoscroll = None;
        self.pressed_mark = self.number_at(event.position);
        if self.pressed_mark.is_some() {
            return;
        }
        let had_selection = self.selection.is_some();
        let at = self.position_at(event.position, event.click_count == 2);
        if event.click_count <= 1
            && let Some(anchor) = at
        {
            self.drag = Some(Drag {
                anchor,
                mark: self.text_mark_at(event.position),
                pointer: event.position,
                had_selection,
            });
            self.select(None, cx);
            return;
        }
        let selection = at.and_then(|at| {
            let block = &self.blocks[at.block];
            match event.click_count {
                2 => block.source_range(word_at(&block.text, at.byte)),
                3.. => Some(block.source_extent()),
                _ => None,
            }
        });
        self.select(selection, cx);
        self.emit_selection(had_selection, cx);
    }

    fn extend(&mut self, mut at: Point<Pixels>, cx: &mut Context<Self>) {
        let viewport = self.list.viewport_bounds();
        if viewport.size.height <= Pixels::ZERO {
            return;
        }
        let bottom = (viewport.bottom() - px(0.01)).max(viewport.top());
        at.y = at.y.clamp(viewport.top(), bottom);
        if let Some(drag) = self.drag
            && let Some(end) = self.position_at(at, false)
        {
            self.select(prose::source_selection(&self.blocks, drag.anchor, end), cx);
        }
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.drag else { return };
        if event.pressed_button != Some(MouseButton::Left) {
            // ボタンを離したあとの移動で範囲を動かさない。
            let at = drag.pointer;
            self.finish_pointer(at, cx);
            return;
        }
        drag.pointer = event.position;
        self.extend(event.position, cx);
        if edge_scroll(self.list.viewport_bounds(), event.position.y) == Pixels::ZERO {
            self.autoscroll = None;
        } else if self.autoscroll.is_none() {
            self.autoscroll = Some(cx.spawn_in(window, async move |view, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    if !matches!(
                        cx.update(|_, cx| view.update(cx, Self::scroll_tick)),
                        Ok(Ok(true))
                    ) {
                        break;
                    }
                }
            }));
        }
    }

    fn scroll_tick(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.drag else { return false };
        // 前回の送りで見えるようになった行まで選択を伸ばす。
        self.extend(drag.pointer, cx);
        let viewport = self.list.viewport_bounds();
        let distance = edge_scroll(viewport, drag.pointer.y);
        let offset = -self.list.scroll_px_offset_for_scrollbar().y;
        let max = self.list.max_offset_for_scrollbar().y;
        let distance = (offset + distance).clamp(Pixels::ZERO, max) - offset;
        if distance != Pixels::ZERO {
            self.list.scroll_by(distance);
            cx.notify();
        }
        true
    }

    fn finish_pointer(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.autoscroll = None;
        let viewport = self.list.viewport_bounds();
        if let Some(id) = self.pressed_mark.take()
            && viewport.contains(&at)
            && self.number_at(at) == Some(id)
        {
            cx.emit(ProseViewEvent::MarkClicked { id });
        }
        if let Some(drag) = self.drag {
            self.extend(at, cx);
            self.drag = None;
            if let Some(id) = drag.mark
                && self.selection.is_none()
                && viewport.contains(&at)
                && self.text_mark_at(at) == Some(id)
            {
                cx.emit(ProseViewEvent::MarkClicked { id });
            }
            self.emit_selection(drag.had_selection, cx);
        }
    }
}

fn edge_scroll(viewport: Bounds<Pixels>, y: Pixels) -> Pixels {
    let edge = px(space::S2).min(viewport.size.height / 2.0);
    if y < viewport.top() + edge {
        -edge
    } else if y > viewport.bottom() - edge {
        edge
    } else {
        Pixels::ZERO
    }
}

impl Render for ProseView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body_size = cx.theme().typography.body;
        if self
            .body_size
            .replace(body_size)
            .is_some_and(|size| size != body_size)
        {
            self.list.remeasure();
        }
        let visible = Visible::default();
        self.visible = visible.clone();
        let blocks = self.blocks.clone();
        let marks = self.marks.clone();
        let selection = self.selection.clone();
        let active_mark = self.active_mark;
        let list = list(self.list.clone(), move |index, _, cx| {
            if let Kind::Rule(_) = blocks[index].kind {
                return div()
                    .w_full()
                    .flex_col()
                    .pl(px(PADDING + MARK_GUTTER))
                    .pr(px(PADDING))
                    .pb(px(space::S2))
                    .child(div().h(px(1.0)).bg(hsla(cx.palette().border)))
                    .into_any_element();
            }
            Paragraph {
                index,
                blocks: blocks.clone(),
                marks: marks.clone(),
                active_mark,
                selection: selection
                    .as_ref()
                    .and_then(|range| blocks[index].display_range(range.clone())),
                visible: visible.clone(),
            }
            .into_any_element()
        })
        .size_full()
        .py(px(PADDING));

        let view = cx.entity();
        let mouse = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let drag_view = view.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && drag_view.read(cx).drag.is_some() {
                        drag_view.update(cx, |view, cx| view.mouse_move(event, window, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let state = view.read(cx);
                        if state.drag.is_some() || state.pressed_mark.is_some() {
                            view.update(cx, |view, cx| view.finish_pointer(event.position, cx));
                        }
                    }
                });
            },
        )
        .absolute()
        .size_0();
        div()
            .id(self.id.clone())
            .size_full()
            .overflow_hidden()
            .bg(hsla(cx.palette().surface))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::select_all))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .child(mouse)
            .child(list)
    }
}

struct Paragraph {
    index: usize,
    blocks: Rc<[Block]>,
    marks: Rc<[Vec<BlockMark>]>,
    active_mark: Option<u64>,
    selection: Option<Range<usize>>,
    visible: Visible,
}

struct VisibleBlock {
    index: usize,
    origin: Point<Pixels>,
    text_bounds: Bounds<Pixels>,
    row_height: Pixels,
    layout: Rc<ParagraphLayout>,
    numbers: Vec<NumberHit>,
}

impl VisibleBlock {
    fn character_at(&self, at: Point<Pixels>) -> Option<usize> {
        if !self.text_bounds.contains(&at) {
            return None;
        }
        let local = at - self.origin;
        let index = prose::glyph_row(
            local.x.into(),
            local.y.into(),
            self.row_height.into(),
            |i| {
                let row = self.layout.rows.get(i)?;
                Some((row.x.end - row.x.start).into())
            },
        )?;
        let row = &self.layout.rows[index];
        let line = &self.layout.lines[row.line].0.unwrapped_layout;
        let byte = row.line_start + line.index_for_x(local.x + row.x.start)?;
        row.range.contains(&byte).then_some(byte)
    }
}

fn block_at(visible: &[VisibleBlock], at: Point<Pixels>) -> Option<&VisibleBlock> {
    // 段落の間の余白では、直前の段落の末尾を使う。
    let index = visible
        .partition_point(|block| block.origin.y <= at.y)
        .saturating_sub(1);
    visible.get(index)
}

#[derive(Clone, Copy)]
struct NumberHit {
    id: u64,
    bounds: Bounds<Pixels>,
}

struct Number {
    hit: NumberHit,
    label: ShapedLine,
    hitbox: Hitbox,
    active: bool,
}

struct Placement {
    origin: Point<Pixels>,
    row_height: Pixels,
    layout: Rc<ParagraphLayout>,
    numbers: Vec<Number>,
    prefix: Option<ShapedLine>,
    text_hitbox: Hitbox,
}

type LayoutCache = Rc<RefCell<Option<(Pixels, Rc<ParagraphLayout>)>>>;

struct Measured {
    layout: LayoutCache,
    prefix: Option<ShapedLine>,
}

impl Paragraph {
    fn insets(&self, prefix: Option<&ShapedLine>) -> (Pixels, Pixels) {
        let indent = match self.blocks[self.index].kind {
            Kind::Item(_) => px(space::S8).max(prefix.unwrap().width + px(space::S2)),
            Kind::Quote => px(space::S8),
            Kind::Code => px(space::S2),
            _ => Pixels::ZERO,
        };
        (px(PADDING + MARK_GUTTER) + indent, px(PADDING))
    }

    fn top(&self) -> Pixels {
        match self.blocks[self.index].kind {
            Kind::Code => px(space::S2),
            _ => Pixels::ZERO,
        }
    }

    fn text_width(width: Pixels, insets: (Pixels, Pixels), code: bool) -> Pixels {
        let code_padding = if code { px(space::S2) } else { Pixels::ZERO };
        (width - insets.0 - insets.1 - code_padding).max(px(1.0))
    }
}

impl Element for Paragraph {
    type RequestLayoutState = Measured;
    type PrepaintState = Placement;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Measured) {
        let blocks = self.blocks.clone();
        let index = self.index;
        let block = &blocks[index];
        let prefix = match &block.kind {
            Kind::Item(marker) => Some(label(
                marker.clone().into(),
                hsla(cx.palette().muted),
                font_size(block, cx),
                false,
                window,
            )),
            _ => None,
        };
        let insets = self.insets(prefix.as_ref());
        let top = self.top();
        let layout = LayoutCache::default();
        let cache = Rc::clone(&layout);
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        let id = window.request_measured_layout(style, move |known, available, window, cx| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                _ => px(640.0),
            });
            let block = &blocks[index];
            let font = font_size(block, cx);
            let wrap_width = Self::text_width(width, insets, block.kind == Kind::Code);
            let mut cache = cache.borrow_mut();
            if cache.as_ref().is_none_or(|(width, _)| *width != wrap_width) {
                *cache = Some((
                    wrap_width,
                    Rc::new(ParagraphLayout::new(block, font, wrap_width, window, cx)),
                ));
            }
            let height = px(line::body(font)) * cache.as_ref().unwrap().1.rows.len();
            size(width, height + top * 2.0 + px(space::S2))
        });
        (id, Measured { layout, prefix })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        measured: &mut Measured,
        window: &mut Window,
        cx: &mut App,
    ) -> Placement {
        let block = &self.blocks[self.index];
        let insets = self.insets(measured.prefix.as_ref());
        let width = Self::text_width(bounds.size.width, insets, block.kind == Kind::Code);
        let font = font_size(block, cx);
        let row_height = px(line::body(font));
        let layout = match measured.layout.borrow_mut().take() {
            Some((last_width, layout)) if last_width == width => layout,
            _ => Rc::new(ParagraphLayout::new(block, font, width, window, cx)),
        };
        let origin = bounds.origin + point(insets.0, self.top());
        let text_hitbox = window.insert_hitbox(
            Bounds::new(origin, size(width, row_height * layout.rows.len())),
            HitboxBehavior::Normal,
        );
        let palette = cx.palette();
        let mut markers: Vec<_> = self.marks[self.index]
            .iter()
            .filter_map(|mark| {
                mark.number
                    .map(|number| (layout.row_for(mark.range.start), number, mark.id))
            })
            .collect();
        markers.sort_unstable();
        let mut numbers = Vec::new();
        for group in markers.chunk_by(|a, b| a.0 == b.0) {
            let row = group[0].0;
            let labels = marker_labels(group, self.active_mark);
            let right = bounds.left() + px(PADDING + MARK_GUTTER);
            let mut left = right
                - labels
                    .iter()
                    .map(|label| marker_width(&label.text))
                    .sum::<Pixels>();
            let height = px(line::body(text::XS));
            let top = origin.y + row_height * row + (row_height - height) / 2.0;
            for marker in labels {
                let width = marker_width(&marker.text);
                let bounds = Bounds::new(point(left, top), size(width - px(space::S1), height));
                left += width;
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                let color = if marker.active {
                    palette.on_accent
                } else {
                    palette.accent
                };
                numbers.push(Number {
                    hit: NumberHit {
                        id: marker.id,
                        bounds,
                    },
                    label: label(marker.text.into(), hsla(color), text::XS, true, window),
                    hitbox,
                    active: marker.active,
                });
            }
        }
        Placement {
            origin,
            row_height,
            layout,
            numbers,
            prefix: measured.prefix.clone(),
            text_hitbox,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Measured,
        placement: &mut Placement,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Placement {
            origin,
            row_height,
            layout,
            numbers,
            prefix,
            text_hitbox,
        } = placement;
        let (origin, row_height) = (*origin, *row_height);
        let palette = *cx.palette();
        let accent = hsla(palette.accent);
        let left = bounds.left() + px(PADDING + MARK_GUTTER);
        let height = row_height * layout.rows.len();
        match self.blocks[self.index].kind {
            Kind::Code => window.paint_quad(gpui::quad(
                Bounds::new(
                    point(left, bounds.top()),
                    size(
                        (bounds.right() - px(PADDING) - left).max(Pixels::ZERO),
                        height + self.top() * 2.0,
                    ),
                ),
                px(radius::SM),
                hsla(palette.surface_sunken),
                px(0.0),
                gpui::transparent_black(),
                gpui::BorderStyle::Solid,
            )),
            Kind::Quote => window.paint_quad(fill(
                Bounds::new(point(left, origin.y), size(px(2.0), height)),
                hsla(palette.border),
            )),
            _ => {}
        }
        // 本文、範囲の地色、行末の印を右の余白の手前で揃えて切る。
        let text_bounds = Bounds::new(
            origin,
            size(
                (bounds.right() - px(PADDING) - origin.x).max(Pixels::ZERO),
                height,
            ),
        );
        window.with_content_mask(
            Some(ContentMask {
                bounds: text_bounds,
            }),
            |window| {
                let viewport = window.content_mask().bounds;
                for (range, opacity) in mark_fills(&self.marks[self.index], self.active_mark) {
                    layout.paint_range(
                        range,
                        origin,
                        row_height,
                        viewport,
                        accent.opacity(opacity),
                        window,
                    );
                }
                if let Some(range) = &self.selection {
                    layout.paint_range(
                        range.clone(),
                        origin,
                        row_height,
                        viewport,
                        accent.opacity(0.24),
                        window,
                    );
                }
                for (line, row) in &layout.lines {
                    let start = origin + point(Pixels::ZERO, row_height * *row);
                    if start.y >= viewport.bottom() {
                        break;
                    }
                    if start.y + line.size(row_height).height > viewport.top() {
                        let _ = line.paint(start, row_height, TextAlign::Left, None, window, cx);
                    }
                }
            },
        );
        if let Some(prefix) = prefix {
            let _ = prefix.paint(
                point(left, origin.y),
                row_height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
        window.set_cursor_style(CursorStyle::IBeam, text_hitbox);
        for number in numbers.iter() {
            let bounds = number.hit.bounds;
            let color = if number.active {
                accent
            } else {
                hsla(palette.accent_soft)
            };
            window.paint_quad(gpui::quad(
                bounds,
                px(radius::SM),
                color,
                px(0.0),
                gpui::transparent_black(),
                gpui::BorderStyle::Solid,
            ));
            let x = bounds.left() + (bounds.size.width - number.label.width) / 2.0;
            let _ = number.label.paint(
                point(x, bounds.top()),
                bounds.size.height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
            window.set_cursor_style(CursorStyle::PointingHand, &number.hitbox);
        }
        self.visible.borrow_mut().push(VisibleBlock {
            index: self.index,
            origin,
            text_bounds,
            row_height,
            layout: layout.clone(),
            numbers: numbers.iter().map(|number| number.hit).collect(),
        });
    }
}

/// 重なった印を区間ごとに塗る。重なりが多くても本文を覆い隠さない濃さに留める。
fn mark_fills(marks: &[BlockMark], active: Option<u64>) -> Vec<(Range<usize>, f32)> {
    let mut edges = Vec::with_capacity(marks.len() * 2);
    for mark in marks {
        let strength = if active == Some(mark.id) { 2i64 } else { 1 };
        edges.extend([(mark.range.start, strength), (mark.range.end, -strength)]);
    }
    edges.sort_unstable();
    let mut strength = 0;
    let mut start = 0;
    let mut ranges = Vec::new();
    for (end, change) in edges {
        if strength > 0 && end > start {
            ranges.push((start..end, 0.12 + (strength.min(4) - 1) as f32 * 0.06));
        }
        strength += change;
        start = end;
    }
    ranges
}

struct MarkerLabel {
    text: String,
    id: u64,
    active: bool,
}

fn marker_width(text: &str) -> Pixels {
    px(text::XS * 0.5 * text.len() as f32 + space::S3)
}

/// 番号の小さい順に詰め、残りは同じ行の「+n」にまとめる。
fn marker_labels(group: &[(usize, u32, u64)], active: Option<u64>) -> Vec<MarkerLabel> {
    let mut labels: Vec<_> = group
        .iter()
        .take(MARK_SLOTS)
        .map(|&(_, number, id)| MarkerLabel {
            text: number.to_string(),
            id,
            active: active == Some(id),
        })
        .collect();
    loop {
        let hidden = &group[labels.len()..];
        let width = labels
            .iter()
            .map(|label| marker_width(&label.text))
            .sum::<Pixels>();
        if hidden.is_empty() && width <= px(MARK_GUTTER) {
            break;
        }
        let mut summary = format!("+{}", hidden.len());
        if marker_width(&summary) > px(MARK_GUTTER) {
            summary = "+…".into();
        }
        if labels.len() < MARK_SLOTS && width + marker_width(&summary) <= px(MARK_GUTTER) {
            // 強調した番号がこの中にあれば、次に大きい番号を選べるようにする。
            let selected = hidden.iter().position(|&(_, _, id)| active == Some(id));
            let next = selected.map_or(0, |i| (i + 1) % hidden.len());
            labels.push(MarkerLabel {
                text: summary,
                id: hidden[next].2,
                active: selected.is_some(),
            });
            break;
        }
        labels.pop();
    }
    labels
}

fn label(
    text: SharedString,
    color: Hsla,
    font_size: f32,
    numeric: bool,
    window: &Window,
) -> ShapedLine {
    let weight = if numeric {
        weight::BOLD
    } else {
        weight::REGULAR
    };
    let font = if numeric { mono(weight) } else { sans(weight) };
    let run = TextRun {
        len: text.len(),
        font,
        color,
        background_color: None,
        underline: window.text_style().underline,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text, px(font_size), &[run], None)
}

fn font_size(block: &Block, cx: &App) -> f32 {
    if block.kind == Kind::Code {
        text::MONO_MIN
    } else {
        cx.theme().typography.body
    }
}

struct Row {
    range: Range<usize>,
    line: usize,
    line_start: usize,
    x: Range<Pixels>,
    newline: bool,
}

struct ParagraphLayout {
    lines: Vec<(WrappedLine, usize)>,
    rows: Vec<Row>,
}

impl ParagraphLayout {
    fn new(block: &Block, font_size: f32, width: Pixels, window: &Window, cx: &App) -> Self {
        let mut lines = Vec::new();
        let mut rows = Vec::new();
        let color = hsla(cx.palette().text);
        let mut offset = 0;
        let mut logical = block.text.split('\n').peekable();
        while let Some(content) = logical.next() {
            let runs = runs(block, content, offset, color, window.text_style().underline);
            let line = window
                .text_system()
                .shape_text(
                    SharedString::new(content),
                    px(font_size),
                    &runs,
                    Some(width),
                    None,
                )
                .expect("ProseView の文字を組版できない")
                .pop()
                .unwrap();
            let first_row = rows.len();
            let mut start = 0;
            let mut left = Pixels::ZERO;
            for (end, right) in line
                .wrap_boundaries()
                .iter()
                .map(|boundary| {
                    let glyph = &line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix];
                    (glyph.index, glyph.position.x)
                })
                .chain([(line.len(), line.unwrapped_layout.width)])
            {
                let end = end.max(start);
                rows.push(Row {
                    range: offset + start..offset + end,
                    line: lines.len(),
                    line_start: offset,
                    x: left..right,
                    newline: false,
                });
                (start, left) = (end, right);
            }
            rows.last_mut().unwrap().newline = logical.peek().is_some();
            offset += content.len() + 1;
            lines.push((line, first_row));
        }
        Self { lines, rows }
    }

    fn row_for(&self, index: usize) -> usize {
        self.rows
            .partition_point(|row| row.range.start <= index)
            .saturating_sub(1)
    }

    fn hit(&self, position: Point<Pixels>, row_height: Pixels) -> usize {
        if position.y < Pixels::ZERO {
            return self.rows[0].range.start;
        }
        let row_index = (position.y / row_height) as usize;
        let Some(row) = self.rows.get(row_index) else {
            return self.rows.last().unwrap().range.end;
        };
        let x = position.x + row.x.start;
        if x <= row.x.start {
            return row.range.start;
        }
        if x >= row.x.end {
            return row.range.end;
        }
        let line = &self.lines[row.line].0.unwrapped_layout;
        let index = line.closest_index_for_x(x);
        (row.line_start + index).clamp(row.range.start, row.range.end)
    }

    fn paint_range(
        &self,
        range: Range<usize>,
        origin: Point<Pixels>,
        row_height: Pixels,
        viewport: Bounds<Pixels>,
        color: Hsla,
        window: &mut Window,
    ) {
        let first_visible = ((viewport.top() - origin.y) / row_height) as usize;
        let first = self.row_for(range.start).max(first_visible);
        for (index, row) in self.rows.iter().enumerate().skip(first) {
            let y = origin.y + row_height * index;
            if y >= viewport.bottom() || row.range.start >= range.end {
                break;
            }
            let start = row.range.start.max(range.start);
            let end = row.range.end.min(range.end);
            let newline = row.newline && range.end > row.range.end;
            if start >= end && !newline {
                continue;
            }
            let line = &self.lines[row.line].0.unwrapped_layout;
            let left = line.x_for_index(start - row.line_start) - row.x.start;
            let mut right = line.x_for_index(end - row.line_start) - row.x.start;
            if newline {
                right += px(space::S1);
            }
            window.paint_quad(fill(
                Bounds::new(
                    point(origin.x + left.min(right), y),
                    size((right - left).abs().max(px(1.0)), row_height),
                ),
                color,
            ));
        }
    }
}

fn runs(
    block: &Block,
    text: &str,
    offset: usize,
    color: Hsla,
    underline: Option<UnderlineStyle>,
) -> Vec<TextRun> {
    let punctuation = kinsoku::trim_pairs(text);
    let fonts = [weight::REGULAR, weight::BOLD]
        .map(|weight| [sans(weight), sans_halt(weight), mono(weight)]);
    let in_ranges = |ranges: &[Range<usize>], i: usize| {
        ranges
            .get(ranges.partition_point(|range| range.end <= i))
            .is_some_and(|range| range.contains(&i))
    };
    let mut runs: Vec<TextRun> = Vec::new();
    for (i, ch) in text.char_indices() {
        let bold = block.kind == Kind::Heading || in_ranges(&block.bold, offset + i);
        let family = if block.kind == Kind::Code || in_ranges(&block.mono, offset + i) {
            2
        } else {
            usize::from(in_ranges(&punctuation, i))
        };
        let font = &fonts[usize::from(bold)][family];
        if let Some(run) = runs.last_mut().filter(|run| run.font == *font) {
            run.len += ch.len_utf8();
        } else {
            runs.push(TextRun {
                len: ch.len_utf8(),
                font: font.clone(),
                color,
                background_color: None,
                underline,
                strikethrough: None,
            });
        }
    }
    runs
}
