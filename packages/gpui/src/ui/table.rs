//! 見出しと先頭列を固定できる、小さな表。

use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, ContentMask, Element, ElementId, Entity,
    FocusHandle, GlobalElementId, InspectorElementId, InteractiveElement, IntoElement,
    KeyDownEvent, LayoutId, ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, Style, Styled, Window, div, outline, point, prelude::FluentBuilder,
    px, relative, size,
};

use super::button::{Badge, Tone};
use super::{ActiveTheme, hsla, mono, sans};
use crate::core::{line, table};
use crate::tokens::{Density, Palette, space, text, weight};

pub use crate::core::table::{Align, Width};

const MIN_COLUMN_WIDTH: f32 = 96.0;

type RowHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type SelectionLostHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// 表の列。キーは表の中で一意にする。
pub struct Column {
    key: SharedString,
    label: SharedString,
    sizing: table::Sizing,
    align: Align,
    sticky: bool,
}

impl Column {
    pub fn new(key: impl Into<SharedString>) -> Self {
        let key = key.into();
        Self {
            label: key.clone(),
            key,
            sizing: table::Sizing {
                width: Width::Auto,
                min_width: MIN_COLUMN_WIDTH,
            },
            align: Align::Left,
            sticky: false,
        }
    }

    /** 見出しに表示する文字。既定は列のキー。 */
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /** 幅の決め方。既定は Auto。 */
    pub fn width(mut self, width: Width) -> Self {
        self.sizing.width = width;
        self
    }

    /** Auto と Flex の最小幅を論理ピクセルで指定する。既定は96。 */
    pub fn min_width(mut self, width: f32) -> Self {
        self.sizing.min_width = width;
        self
    }

    /** 見出しとセルの横方向の位置。既定は左揃え。 */
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /** 先頭列を横スクロールの間も左に残す。2列目以降では効かない。 */
    pub fn sticky(mut self) -> Self {
        self.sticky = true;
        self
    }
}

/// 表のセルに表示する内容。
pub struct Cell {
    content: AnyElement,
    isolates_mouse: bool,
}

impl Cell {
    fn passive(content: impl IntoElement) -> Self {
        Self {
            content: content.into_any_element(),
            isolates_mouse: false,
        }
    }

    /** 折り返す文字。改行も表示する。 */
    pub fn text(value: impl Into<SharedString>) -> Self {
        Self::passive(value.into())
    }

    /** 数値、識別子、コードなど、等幅で揃える文字。 */
    pub fn mono(value: impl Into<SharedString>) -> Self {
        Self::passive(div().font(mono(weight::REGULAR)).child(value.into()))
    }

    /** 数値を等幅で表示する。書式は呼び出し側で指定できる。 */
    pub fn number(value: impl ToString) -> Self {
        Self::mono(value.to_string())
    }

    /** 小さな状態の印を表示する。 */
    pub fn badge(label: impl Into<SharedString>, tone: Tone) -> Self {
        Self::passive(Badge::new(label).tone(tone))
    }

    /** 任意の GPUI の要素を置く。要素の中をクリックしても行は選択・起動されない。 */
    pub fn element(element: impl IntoElement) -> Self {
        Self {
            content: element.into_any_element(),
            isolates_mouse: true,
        }
    }

    /** 値がないセルに「—」を表示する。 */
    pub fn empty() -> Self {
        Self::passive("—")
    }
}

/// 表の行。キーは表の中で一意にし、並びが変わっても同じ行には同じキーを使う。
pub struct Row {
    key: SharedString,
    cells: Vec<Cell>,
    on_click: Option<RowHandler>,
}

impl Row {
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            cells: Vec::new(),
            on_click: None,
        }
    }

    /** 列の順にセルを足す。足りないセルは「—」で表示する。 */
    pub fn cell(mut self, cell: Cell) -> Self {
        self.cells.push(cell);
        self
    }

    /** 行をクリックしたときか、行を選んで Enter を押したときの処理。 */
    pub fn on_click(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// 縦横にスクロールする表。幅は親に合わせる。
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    columns: Vec<Column>,
    rows: Vec<Row>,
    height: Option<Pixels>,
    density: Option<Density>,
    empty_message: SharedString,
    selectable: bool,
    selected: Option<Option<SharedString>>,
    on_select: Option<RowHandler>,
    on_selection_lost: Option<SelectionLostHandler>,
    scroll: Option<ScrollHandle>,
}

impl Table {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            columns: Vec::new(),
            rows: Vec::new(),
            height: None,
            density: None,
            empty_message: "表示する行がありません".into(),
            selectable: false,
            selected: None,
            on_select: None,
            on_selection_lost: None,
            scroll: None,
        }
    }

    /** 表示順に列を足す。 */
    pub fn column(mut self, column: Column) -> Self {
        self.columns.push(column);
        self
    }

    /** 表示順に行を足す。 */
    pub fn row(mut self, row: Row) -> Self {
        self.rows.push(row);
        self
    }

    /** スクロール領域の固定の高さ。省略すると、行と列がある表は320px、空の表は120px。 */
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /** 表だけの密度。省くとテーマの密度を使う。 */
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }

    /** 行がないとき、または列がないときの文。 */
    pub fn empty_message(mut self, message: impl Into<SharedString>) -> Self {
        self.empty_message = message.into();
        self
    }

    /** 行の単一選択を有効にする。マウスか上下キーで選択できる。 */
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /** 選択中の行を呼び出し側で指定する。None は選択なし。省略すると表が選択を保持する。 */
    pub fn selected(mut self, key: Option<SharedString>) -> Self {
        self.selected = Some(key);
        self
    }

    /** 選択が変わった行のキーを受け取る。選択は selectable で有効にする。 */
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /** 表に表示されていた選択行が消えたときに呼ぶ。呼び出し側で選択を保持する場合はキーを消す。 */
    pub fn on_selection_lost(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_selection_lost = Some(Rc::new(handler));
        self
    }

    /** 呼び出し側からもスクロール位置を読み書きするためのハンドル。 */
    pub fn track_scroll(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }
}

struct State {
    scroll: ScrollHandle,
    focus: FocusHandle,
    selected: Option<SharedString>,
    visible_selection: Option<SharedString>,
    pending_selection: Option<SharedString>,
}

impl State {
    fn selection<'a>(
        &'a self,
        controlled: &'a Option<Option<SharedString>>,
    ) -> Option<&'a SharedString> {
        controlled.as_ref().unwrap_or(&self.selected).as_ref()
    }

    fn requested_selection<'a>(
        &'a self,
        controlled: &'a Option<Option<SharedString>>,
    ) -> Option<&'a SharedString> {
        self.pending_selection
            .as_ref()
            .or_else(|| self.selection(controlled))
    }

    fn select(
        state: &Entity<Self>,
        controlled: &Option<Option<SharedString>>,
        key: &SharedString,
        handler: Option<&RowHandler>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if state.read(cx).requested_selection(controlled) == Some(key) {
            return;
        }
        if controlled.is_none() {
            state.update(cx, |state, cx| {
                state.selected = Some(key.clone());
                state.visible_selection = Some(key.clone());
                cx.notify();
            });
        } else if handler.is_some() {
            state.update(cx, |state, _| state.pending_selection = Some(key.clone()));
        }
        if let Some(handler) = handler {
            handler(key, window, cx);
        }
    }
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.with_element_namespace(self.id.clone(), |window| {
            window.use_keyed_state("table-state", cx, |_, cx| State {
                scroll: ScrollHandle::new(),
                focus: cx.focus_handle().tab_stop(true),
                selected: None,
                visible_selection: None,
                pending_selection: None,
            })
        });
        let lost = state.update(cx, |state, _| {
            let contains = |key: &SharedString| {
                !self.columns.is_empty() && self.rows.iter().any(|row| &row.key == key)
            };
            let selected = state.selection(&self.selected);
            let visible = selected.filter(|key| contains(key)).cloned();
            let lost = self.selectable
                && visible.is_none()
                && state.visible_selection.is_some()
                && selected == state.visible_selection.as_ref();
            if self.selected.is_some() || visible.is_none() {
                state.selected = None;
            }
            state.visible_selection = visible.filter(|_| self.selectable);
            if self.selected.is_none()
                || !self.selectable
                || state.pending_selection.as_ref().is_some_and(|key| {
                    !contains(key) || self.selected.as_ref().and_then(Option::as_ref) == Some(key)
                })
            {
                state.pending_selection = None;
            }
            lost
        });
        if lost && let Some(handler) = self.on_selection_lost.clone() {
            // 描画中の呼び出し元が状態を更新できるよう、描画の後に通知する。
            window.defer(cx, move |window, cx| handler(window, cx));
        }
        let height = self.height.unwrap_or_else(|| {
            px(if self.rows.is_empty() || self.columns.is_empty() {
                120.0
            } else {
                320.0
            })
        });
        let selectable = self.selectable;
        TableViewport {
            table: Some(self),
            state,
            height,
            selectable,
        }
    }
}

struct TableViewport {
    table: Option<Table>,
    state: Entity<State>,
    height: Pixels,
    selectable: bool,
}

impl Element for TableViewport {
    type RequestLayoutState = ();
    type PrepaintState = AnyElement;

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
    ) -> (LayoutId, ()) {
        let style = Style {
            size: size(relative(1.0).into(), self.height.into()),
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let table = self.table.take().unwrap();
        let mut child = table.content(bounds.size, &self.state, cx);
        child.prepaint_as_root(
            bounds.origin,
            bounds.size.map(AvailableSpace::Definite),
            window,
            cx,
        );
        child
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        child: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
        if self.selectable
            && window.last_input_was_keyboard()
            && self.state.read(cx).focus.is_focused(window)
        {
            let mut ring = outline(bounds, hsla(cx.palette().focus), BorderStyle::Solid);
            ring.border_widths = px(2.0).into();
            window.paint_quad(ring);
        }
    }
}

impl Table {
    fn content(self, viewport: gpui::Size<Pixels>, state: &Entity<State>, cx: &App) -> AnyElement {
        let palette = *cx.palette();
        let [py, pad_x] = self.density.unwrap_or(cx.theme().density).cell_padding;
        let has_header = !self.columns.is_empty();
        let header_height = if has_header {
            px(line::tight(text::SM) + py * 2.0 + 1.0).min(viewport.height)
        } else {
            px(0.0)
        };
        let scroll = self.scroll.unwrap_or_else(|| state.read(cx).scroll.clone());
        let sizing: Vec<_> = self.columns.iter().map(|column| column.sizing).collect();
        let columns = table::layout(&sizing, f32::from(viewport.width));
        // 表示領域を先頭列だけで覆う幅では固定を解き、残りの列にスクロールできるようにする。
        let sticky_width = columns.widths.first().copied().filter(|width| {
            self.columns[0].sticky && columns.overflow > 0.0 && px(*width) < viewport.width
        });
        let sticky_width = px(sticky_width.unwrap_or_default());
        let scrollable = columns.overflow > 0.0;
        // 端数で横にスクロールしない場合も、罫線と行の背景は表示領域の右端まで描く。
        let row_width = if scrollable {
            px(columns.total_width)
        } else {
            viewport.width
        };
        let last_width = px(columns.widths.last().copied().unwrap_or_default());
        let panes = Panes {
            scroll: scroll.clone(),
            header_height,
            sticky_width,
            overflow: px(columns.overflow),
            reveal_at_end: (sticky_width + last_width.min(viewport.width) - viewport.width)
                .max(px(0.0)),
            border: hsla(palette.border),
        };
        let empty = self.rows.is_empty() || !has_header;
        let selectable = self.selectable && !empty;
        let selected = state.read(cx).selection(&self.selected);
        let focus = state.read(cx).focus.clone();
        let keys: Vec<_> = self.rows.iter().map(|row| row.key.clone()).collect();
        let actions: Vec<_> = self.rows.iter().map(|row| row.on_click.clone()).collect();
        let header = has_header.then(|| {
            let row = div()
                .id("head")
                .role(Role::Row)
                .flex()
                .flex_none()
                .w(row_width)
                .h(header_height)
                .border_b_1()
                .border_color(hsla(palette.border_strong))
                .bg(hsla(palette.surface))
                .font(sans(weight::BOLD))
                .text_size(px(text::SM))
                .text_color(hsla(palette.muted))
                .line_height(px(line::tight(text::SM)))
                .children(self.columns.iter().zip(&columns.widths).enumerate().map(
                    |(index, (column, &width))| {
                        let cell = cell_box(column, width, pad_x)
                            .role(Role::ColumnHeader)
                            .whitespace_nowrap()
                            .child(div().min_w_0().truncate().child(column.label.clone()));
                        panes.column(cell, index)
                    },
                ));
            panes.place(row, Region::Header)
        });
        let rows = self
            .rows
            .into_iter()
            .enumerate()
            .filter(|_| has_header)
            .map(|(index, row)| {
                let is_selected = selectable && selected == Some(&row.key);
                let state = state.clone();
                let focus = focus.clone();
                let on_select = self.on_select.clone();
                let controlled = self.selected.clone();
                let key = row.key.clone();
                let clickable = selectable || row.on_click.is_some();
                let mut cells = row.cells.into_iter();
                let row = div()
                    .id(SharedString::from(format!("row-{}", row.key)))
                    .role(Role::Row)
                    .flex()
                    .flex_none()
                    .w(row_width)
                    .when(index + 1 < keys.len(), |el| {
                        el.border_b_1().border_color(hsla(palette.border))
                    })
                    .when(selectable, |el| el.aria_selected(is_selected))
                    .when(is_selected, |el| el.bg(hsla(palette.selected)))
                    .when(!is_selected, |el| {
                        let mut hover = hsla(palette.surface_sunken);
                        hover.a *= 0.6;
                        el.hover(move |style| style.bg(hover))
                    })
                    .when(!selectable && clickable, |el| {
                        el.focusable()
                            .tab_index(0)
                            .focus_visible(move |style| style.bg(hsla(palette.selected)))
                    })
                    .when(clickable, |el| {
                        el.cursor_pointer().on_click(move |_, window, cx| {
                            if selectable {
                                focus.focus(window, cx);
                                State::select(
                                    &state,
                                    &controlled,
                                    &key,
                                    on_select.as_ref(),
                                    window,
                                    cx,
                                );
                            }
                            if let Some(action) = &row.on_click {
                                action(&key, window, cx);
                            }
                        })
                    })
                    .children(self.columns.iter().zip(&columns.widths).enumerate().map(
                        |(index, (column, &width))| {
                            let cell = cells.next().unwrap_or_else(Cell::empty);
                            let cell = cell_box(column, width, pad_x)
                                .role(Role::Cell)
                                .py(px(py))
                                .when(cell.isolates_mouse, |el| {
                                    el.on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                                })
                                .when(index == 0 && is_selected, |el| {
                                    el.relative().child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_0()
                                            .bottom_0()
                                            .w(px(space::S1))
                                            .bg(hsla(palette.accent)),
                                    )
                                })
                                .child(div().min_w_0().max_w_full().child(cell.content));
                            panes.column(cell, index)
                        },
                    ));
                panes.place(row, Region::Body)
            });
        let mut content = div()
            .id(self.id)
            .role(Role::Table)
            .w(viewport.width)
            .h(viewport.height)
            .pr(panes.reveal_at_end)
            .flex()
            .flex_col()
            .overflow_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&scroll)
            .bg(hsla(palette.surface))
            .font(sans(weight::REGULAR))
            .text_size(px(text::MD))
            .line_height(px(line::body(text::MD)))
            .text_color(hsla(palette.text))
            .children(header)
            .children(rows);
        if empty {
            let message = empty_state(self.empty_message, palette, viewport.width);
            content = content.child(panes.place(message, Region::Empty));
        }
        if selectable {
            let state = state.clone();
            let controlled = self.selected;
            content = content
                .track_focus(&focus)
                .aria_keyshortcuts("ArrowUp ArrowDown")
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() || !focus.is_focused(window) {
                        return;
                    }
                    let state_now = state.read(cx);
                    let index_of = |key: &SharedString| keys.iter().position(|row| row == key);
                    let current = state_now
                        .requested_selection(&controlled)
                        .and_then(index_of);
                    let last = keys.len() - 1;
                    let next = match event.keystroke.key.as_str() {
                        "up" => current.map_or(last, |index| index.saturating_sub(1)),
                        "down" => current.map_or(0, |index| (index + 1).min(last)),
                        "enter" => {
                            if let Some(index) = state_now.selection(&controlled).and_then(index_of)
                                && let Some(action) = &actions[index]
                            {
                                action(&keys[index], window, cx);
                                cx.stop_propagation();
                            }
                            return;
                        }
                        _ => return,
                    };
                    reveal_row(&scroll, next, header_height);
                    State::select(
                        &state,
                        &controlled,
                        &keys[next],
                        self.on_select.as_ref(),
                        window,
                        cx,
                    );
                    window.refresh();
                    cx.stop_propagation();
                });
        }
        content.into_any_element()
    }
}

fn cell_box(column: &Column, width: f32, pad_x: f32) -> gpui::Stateful<gpui::Div> {
    let cell = div()
        .id(column.key.clone())
        .flex()
        .flex_col()
        .flex_none()
        .min_w_0()
        .w(px(width))
        .px(px(pad_x.min(width / 2.0)))
        .justify_center()
        .overflow_hidden();
    match column.align {
        Align::Left => cell.items_start().text_left(),
        Align::Center => cell.items_center().text_center(),
        Align::Right => cell.items_end().text_right(),
    }
}

fn empty_state(message: SharedString, palette: Palette, width: Pixels) -> impl IntoElement {
    div()
        .id("empty")
        .role(Role::Status)
        .w(width)
        .flex_none()
        .px(px(space::S4))
        .py(px(space::S4))
        .text_center()
        .font(sans(weight::BOLD))
        .text_size(px(text::MD))
        .line_height(px(line::tight(text::MD)))
        .text_color(hsla(palette.text))
        .child(message)
}

fn reveal_row(scroll: &ScrollHandle, index: usize, header_height: Pixels) {
    if let (Some(header), Some(row)) =
        (scroll.bounds_for_item(0), scroll.bounds_for_item(index + 1))
    {
        let mut offset = scroll.offset();
        let top = row.top() - header.top();
        let bottom = row.bottom() - header.top();
        let viewport_height = scroll.bounds().size.height;
        if top + offset.y < header_height || row.size.height > viewport_height - header_height {
            offset.y = header_height - top;
        } else if bottom + offset.y > viewport_height {
            offset.y = viewport_height - bottom;
        }
        scroll.set_offset(offset);
    }
}

#[derive(Clone)]
struct Panes {
    scroll: ScrollHandle,
    header_height: Pixels,
    sticky_width: Pixels,
    overflow: Pixels,
    reveal_at_end: Pixels,
    border: gpui::Hsla,
}

impl Panes {
    fn column(&self, child: gpui::Stateful<gpui::Div>, index: usize) -> AnyElement {
        if self.sticky_width == px(0.0) {
            return child.into_any_element();
        }
        if index == 0 {
            let divider = div()
                .absolute()
                .right_0()
                .top_0()
                .bottom_0()
                .w(px(1.0))
                .bg(self.border);
            self.place(child.relative().child(divider), Region::First)
                .into_any_element()
        } else {
            self.place(child, Region::Rest).into_any_element()
        }
    }

    fn place(&self, child: impl IntoElement, region: Region) -> Pane {
        Pane {
            panes: self.clone(),
            region,
            child: child.into_any_element(),
        }
    }
}

#[derive(Clone, Copy)]
enum Region {
    Header,
    Body,
    First,
    Rest,
    Empty,
}

// 子のレイアウトを共有する。スクロールの位置が決まった後に、固定する子だけ座標を戻す。
// 描画と当たり判定には同じマスクを使い、見出しや先頭列の裏への描画とクリックを防ぐ。
struct Pane {
    panes: Panes,
    region: Region,
    child: AnyElement,
}

impl Element for Pane {
    type RequestLayoutState = ();
    type PrepaintState = Option<ContentMask<Pixels>>;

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
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let scroll = self.panes.scroll.offset();
        let viewport = self.panes.scroll.bounds();
        let zero = px(0.0);
        // 末尾の余白に入ったら右端を表示領域に止め、最終列に重なる固定列だけを左へ送る。
        let tail = (-scroll.x - self.panes.overflow).clamp(zero, self.panes.reveal_at_end);
        let retreat = tail;
        let mut origin = viewport.origin;
        let (dx, dy) = match self.region {
            Region::Header => (tail, -scroll.y),
            Region::Body => {
                origin.y += self.panes.header_height;
                (tail, zero)
            }
            Region::First => (-scroll.x - tail - retreat, zero),
            Region::Rest => {
                origin.x += self.panes.sticky_width - retreat;
                (zero, zero)
            }
            Region::Empty => {
                origin.y += self.panes.header_height;
                (-scroll.x, zero)
            }
        };
        let mask = Some(ContentMask {
            bounds: Bounds::from_corners(origin, viewport.bottom_right()),
        });
        window.with_content_mask(mask.clone(), |window| {
            window.with_element_offset(point(dx, dy), |window| self.child.prepaint(window, cx));
        });
        mask
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        mask: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(mask.clone(), |window| self.child.paint(window, cx));
    }
}
