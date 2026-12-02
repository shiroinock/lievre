//! What the two diff views share (hunk-review#1 L1, L2, L8): [`super::unified::UnifiedDiff`] and
//! [`super::split::SplitDiff`] keep the same data about a [`FileDiff`] (the drawn text, the syntax
//! colors, the "viewed" marks), draw a line from the same cells, and lay the same hunk gutter with
//! its sticky checkbox and "+" over the list.
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, Point, SharedString, Stateful, StatefulInteractiveElement, Styled,
    StyledText, UniformListDecoration, WeakEntity, Window, div, px,
};

use super::checkbox::{GUTTER_TARGET, GutterCheckbox};
use super::code_view::{CONTEXT, NUMBER_GAP, highlights};
use super::{ActiveTheme, hsla, mono, sans};
use crate::core::code::Tabs;
use crate::core::diff::{FileDiff, Kind, Row, Side};
use crate::core::line;
use crate::core::syntax::Span;
use crate::tokens::{Palette, radius, text, weight};

pub use super::code_view::{CELL, ROW};

/// The hunk gutter: the checkbox and "+" side by side, each a 24×24 target (WCAG 2.5.8).
pub const GUTTER: f32 = 2.0 * GUTTER_TARGET;
// The controls are one row high, so a one-line hunk holds them.
const _: () = assert!(GUTTER_TARGET <= ROW);

/// The width of the `+`/`−` column: the sign and a space.
pub const SIGN: f32 = 2.0 * CELL;

/// Lines longer than this (in bytes) are drawn in one color by default: a minified file's
/// one long line would otherwise be cut into thousands of colored runs each frame.
pub const COLOR_LIMIT: usize = 1000;

/// The width of a number column for numbers of `digits` digits: the numbers and the gap after.
pub fn number_width(digits: usize) -> f32 {
    digits as f32 * CELL + NUMBER_GAP
}

/// The syntax colors of base and of head, by line (from 0).
type Colors = (Arc<Vec<Vec<Span>>>, Arc<Vec<Vec<Span>>>);

/// What a diff view keeps about the diff it draws. Cheap to clone: the rows are shared.
#[derive(Clone)]
pub(crate) struct Sheet {
    pub diff: Arc<FileDiff>,
    /// Each row's text as drawn (tabs as spaces), with the map back to the source bytes.
    pub shown: Arc<Vec<(SharedString, Tabs)>>,
    colors: Option<Colors>,
    pub color_limit: Option<usize>,
    /// Digits of the widest line number (at least 3).
    pub digits: usize,
    /// The hunk gutter is shown.
    pub hunks: bool,
    /// The "viewed" mark of each hunk (drawn only with the hunk gutter), one per hunk.
    pub viewed: Vec<bool>,
}

impl Default for Sheet {
    fn default() -> Self {
        Self {
            diff: Arc::default(),
            shown: Arc::default(),
            colors: None,
            color_limit: Some(COLOR_LIMIT),
            digits: 3,
            hunks: false,
            viewed: Vec::new(),
        }
    }
}

impl Sheet {
    /// Replaces the diff: the colors and the "viewed" marks are dropped, the color limit and the
    /// gutter stay.
    pub fn set_diff(&mut self, diff: FileDiff) {
        let shown: Vec<(SharedString, Tabs)> = diff
            .rows
            .iter()
            .map(|row| {
                let (text, tabs) = Tabs::expand(&row.text);
                (SharedString::from(text), tabs)
            })
            .collect();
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
        self.colors = None;
    }

    pub fn set_spans(&mut self, base: Vec<Vec<Span>>, head: Vec<Vec<Span>>) {
        self.colors = Some((Arc::new(base), Arc::new(head)));
    }

    pub fn set_viewed(&mut self, mut viewed: Vec<bool>) {
        viewed.resize(self.diff.hunks.len(), false);
        self.viewed = viewed;
    }

    /// The word emphasis of each row (`emphasis`: bytes of the source rows) in the drawn bytes.
    pub fn shown_emphasis(&self, emphasis: Vec<Option<Range<usize>>>) -> Vec<Option<Range<usize>>> {
        emphasis
            .into_iter()
            .zip(self.shown.iter())
            .map(|(e, (_, tabs))| e.map(|r| tabs.shown(r.start)..tabs.shown(r.end)))
            .collect()
    }

    /// The colors of row `i` as drawn in the column of `side`, from that side's file and the row's
    /// line number there (a line is colored as it parses in its file).
    pub fn spans(&self, i: usize, side: Side) -> Vec<Span> {
        let (Some((base, head)), Some(row)) = (&self.colors, self.diff.rows.get(i)) else {
            return Vec::new();
        };
        if row.text.len() > self.color_limit.unwrap_or(usize::MAX) {
            return Vec::new();
        }
        let (file, n) = match side {
            Side::Left => (base, row.old),
            Side::Right => (head, row.new),
        };
        let tabs = &self.shown[i].1;
        n.and_then(|n| (n as usize).checked_sub(1))
            .and_then(|line| file.get(line))
            .map_or_else(Vec::new, |spans| {
                spans
                    .iter()
                    .map(|s| Span {
                        range: tabs.shown(s.range.start)..tabs.shown(s.range.end),
                        token: s.token,
                    })
                    .collect()
            })
    }

    /// The text of row `i` with its colors, the selected bytes and the changed middle.
    pub fn styled(
        &self,
        p: &Palette,
        i: usize,
        side: Side,
        selected: Option<Range<usize>>,
        emphasis: Option<Range<usize>>,
    ) -> StyledText {
        let text = &self.shown[i].0;
        let ground = match self.diff.rows[i].kind {
            Kind::Del => p.diff_del_emphasis,
            _ => p.diff_add_emphasis,
        };
        StyledText::new(text.clone()).with_highlights(highlights(
            p,
            text,
            &self.spans(i, side),
            selected,
            emphasis.map(|r| (r, ground)),
        ))
    }

    /// The gutter over a list whose rows `rows[h]` are hunk `h`'s band: its checkboxes set the
    /// view's mark through `on_toggle`.
    pub fn gutter<V: 'static>(
        &self,
        rows: impl Fn(usize) -> Range<usize>,
        view: WeakEntity<V>,
        on_toggle: fn(&mut V, usize, bool, &mut Context<V>),
    ) -> Gutter {
        let bands = self
            .diff
            .hunks
            .iter()
            .enumerate()
            .map(|(h, hunk)| Band {
                rows: rows(h),
                label: hunk.label(&self.diff.rows).into(),
                header: hunk.header().into(),
                viewed: self.viewed.get(h).copied().unwrap_or(false),
            })
            .collect();
        Gutter::new(bands, move |hunk, viewed, cx| {
            view.update(cx, |this, cx| on_toggle(this, hunk, viewed, cx))
                .ok();
        })
    }
}

/// The frame around a diff view's list: the mono face on the work surface, with CodeView's key
/// context and the view's focus.
pub(crate) fn frame(p: &Palette, id: &'static str, focus: &FocusHandle) -> Stateful<Div> {
    div()
        .id(id)
        .key_context(CONTEXT)
        .track_focus(focus)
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
}

/// The ground of a line: none for context (the frame's `surface-raised`), the soft state colors
/// for deleted and added rows.
pub(crate) fn row_ground(p: &Palette, kind: Kind) -> Option<gpui::Hsla> {
    match kind {
        Kind::Context => None,
        Kind::Del => Some(hsla(p.danger_soft)),
        Kind::Add => Some(hsla(p.success_soft)),
    }
}

/// A line number, right-aligned in a column `width` wide. On a selected row the numbers are muted,
/// as in CodeView.
pub(crate) fn number_cell(p: &Palette, width: f32, n: Option<u32>, selected: bool) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .pr(px(NUMBER_GAP))
        .flex()
        .justify_end()
        .text_color(hsla(if selected { p.muted } else { p.subtle }))
        .children(n.map(|n| SharedString::from(n.to_string())))
}

/// The `+`/`−` column of a row.
pub(crate) fn sign_cell(p: &Palette, row: &Row) -> Div {
    let (sign, color) = match row.kind {
        Kind::Del => ("−", p.danger),
        Kind::Add => ("+", p.success),
        Kind::Context => ("", p.text),
    };
    div()
        .flex_none()
        .w(px(SIGN))
        .text_color(hsla(color))
        .child(sign)
}

/// The code of a row: one line, cut at the right edge.
pub(crate) fn code_cell(styled: StyledText) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .child(styled)
}

/// The gutter strip of one row: part of the hunk's band, or empty space outside hunks.
pub(crate) fn band_cell(p: &Palette, hunk: Option<usize>, viewed: &[bool]) -> impl IntoElement {
    let cell = div().flex_none().w(px(GUTTER)).h_full();
    match hunk {
        None => cell,
        Some(h) if viewed.get(h).copied().unwrap_or(false) => cell
            .bg(hsla(p.selected))
            .child(div().w(px(2.0)).h_full().bg(hsla(p.accent))),
        Some(_) => cell.bg(hsla(p.surface_sunken)),
    }
}

/// One hunk's band in the gutter: its rows, the checkbox's name and tooltip, and its mark.
pub(crate) struct Band {
    pub rows: Range<usize>,
    pub label: SharedString,
    pub header: SharedString,
    pub viewed: bool,
}

/// The checkbox and "+", side by side on the first row of each hunk's band, drawn over the list.
/// They stick to the top of the viewport while the hunk scrolls past, are pushed up by the hunk's
/// end, and never leave their hunk.
pub(crate) struct Gutter {
    bands: Vec<Band>,
    /// The checkbox of hunk `.0` was set to `.1`.
    on_toggle: Rc<dyn Fn(usize, bool, &mut App)>,
}

impl Gutter {
    pub fn new(bands: Vec<Band>, on_toggle: impl Fn(usize, bool, &mut App) + 'static) -> Self {
        Self {
            bands,
            on_toggle: Rc::new(on_toggle),
        }
    }
}

impl UniformListDecoration for Gutter {
    fn compute(
        &self,
        visible: Range<usize>,
        bounds: Bounds<Pixels>,
        scroll: Point<Pixels>,
        item_height: Pixels,
        count: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let p = *cx.palette();
        let h = f32::from(item_height);
        let offset = -f32::from(scroll.y);
        // GPUI hands the decoration the list's bounds already moved by the scroll offset, so
        // the layer is laid out in content coordinates: row i is at i * h, and the viewport's
        // top edge is at `offset`.
        let mut layer = div()
            .relative()
            .w(bounds.size.width)
            .h(px(count as f32 * h));
        for (i, band) in self.bands.iter().enumerate() {
            // A hunk without rows has nowhere to hold the controls.
            if band.rows.is_empty()
                || band.rows.end <= visible.start
                || band.rows.start >= visible.end
            {
                continue;
            }
            let top = band.rows.start as f32 * h;
            let bottom = band.rows.end as f32 * h;
            // sticky: pinned to the viewport's top, never past the band's end.
            let y = top.max(offset).min(bottom - GUTTER_TARGET);
            let on_toggle = self.on_toggle.clone();
            let toggle =
                move |checked: bool, _: &mut Window, cx: &mut App| on_toggle(i, checked, cx);
            let mut controls = div()
                .id(("hunk-controls", i))
                .absolute()
                .top(px(y))
                .left_0()
                .w(px(GUTTER));
            // The rows under the layer take presses too (the views select on them): a press on
            // the checkbox or "+" stops here. The wheel still reaches the list, so the diff
            // scrolls with the pointer over them.
            controls.interactivity().block_mouse_except_scroll();
            layer = layer.child(
                controls
                    .flex()
                    .child(
                        GutterCheckbox::new(("hunk-check", i), band.label.clone())
                            .checked(band.viewed)
                            .tooltip(band.header.clone())
                            .on_toggle(toggle),
                    )
                    .child(comment_button(&p, i)),
            );
        }
        layer.into_any_element()
    }
}

fn comment_button(p: &Palette, i: usize) -> impl IntoElement {
    div()
        .id(("hunk-comment", i))
        .role(gpui::Role::Button)
        .aria_label("コメント")
        .focusable()
        .tab_stop(true)
        .flex_none()
        .size(px(GUTTER_TARGET))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::SM))
        .border_2()
        .border_color(gpui::transparent_black())
        .focus_visible({
            let focus = hsla(p.focus);
            move |s| s.border_color(focus)
        })
        .cursor_pointer()
        .text_color(hsla(p.muted))
        .hover({
            let bg = hsla(p.surface_raised);
            move |s| s.bg(bg)
        })
        .font(sans(weight::BOLD))
        .text_size(px(text::BASE))
        .child("+")
}
