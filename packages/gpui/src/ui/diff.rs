//! The diff parts hunk-review needs (hunk-review#1 L1, L2, L8, L9, L10): diff rows, the hunk
//! gutter with a sticky checkbox and "+", the unified and split views, and the 1列|左右 switch.
//! Every line of the file is drawn (virtualised by uniform_list); nothing is folded.
use std::ops::Range;

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, HighlightStyle, InteractiveElement,
    IntoElement, ParentElement, Pixels, Point, Render, SharedString, StatefulInteractiveElement,
    Styled, StyledText, UniformListDecoration, UniformListScrollHandle, WeakEntity, Window, div,
    prelude::FluentBuilder, px, uniform_list,
};

use super::{ActiveTheme, hsla, mono, sans};
use crate::core::diff::{self, FileDiff, Kind, SplitRow};
use crate::core::line;
use crate::tokens::{Palette, radius, space, text, weight};

/// Row height: the mono face at 14.4px on a 24px line (DESIGN.md「等幅に切り替える」).
pub const ROW: f32 = 24.0;
/// The hunk gutter: wide enough for a 24×24 target (WCAG 2.5.8).
pub const GUTTER: f32 = 24.0;
const NUMBER: f32 = 4.0 * 7.2 + 12.0;
const SIGN: f32 = 2.0 * 7.2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Unified,
    Split,
}

pub struct DiffView {
    pub diff: FileDiff,
    split: Vec<SplitRow>,
    split_bands: Vec<Range<usize>>,
    /// Byte range of the changed middle per row, for the word-level emphasis (unified view).
    emphasis: Vec<Option<Range<usize>>>,
    /// The same for the split view, from the rows that sit side by side.
    split_emphasis: Vec<Option<Range<usize>>>,
    pub viewed: Vec<bool>,
    pub layout: Layout,
    pub scroll: UniformListScrollHandle,
}

impl DiffView {
    pub fn new(base: &str, head: &str) -> Self {
        let diff = diff::diff(base, head, 3);
        let (split, split_bands) = diff::split(&diff);
        let emphasis = diff::emphasis(&diff);
        let split_emphasis = diff::split_emphasis(&diff, &split);
        let viewed = vec![false; diff.hunks.len()];
        Self {
            diff,
            split,
            split_bands,
            emphasis,
            split_emphasis,
            viewed,
            layout: Layout::Unified,
            scroll: UniformListScrollHandle::new(),
        }
    }

    fn row_count(&self) -> usize {
        match self.layout {
            Layout::Unified => self.diff.rows.len(),
            Layout::Split => self.split.len(),
        }
    }

    pub fn band(&self, hunk: usize) -> Range<usize> {
        match self.layout {
            Layout::Unified => self.diff.hunks[hunk].rows.clone(),
            Layout::Split => self.split_bands[hunk].clone(),
        }
    }
}

fn row_bg(p: &Palette, kind: Option<Kind>) -> gpui::Hsla {
    hsla(match kind {
        Some(Kind::Context) => p.surface_raised,
        Some(Kind::Del) => p.danger_soft,
        Some(Kind::Add) => p.success_soft,
        None => p.diff_filler,
    })
}

/// The gutter strip of one row: part of the hunk's band, or empty space outside hunks.
fn band_cell(p: &Palette, hunk: Option<usize>, viewed: &[bool]) -> impl IntoElement {
    let cell = div().flex_none().w(px(GUTTER)).h_full();
    match hunk {
        None => cell,
        Some(h) if viewed[h] => cell
            .bg(hsla(p.selected))
            .child(div().w(px(2.0)).h_full().bg(hsla(p.accent))),
        Some(_) => cell.bg(hsla(p.surface_sunken)),
    }
}

fn number(p: &Palette, n: Option<u32>) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(NUMBER))
        .pr(px(12.0))
        .flex()
        .justify_end()
        .text_color(hsla(p.subtle))
        .children(n.map(|n| n.to_string()))
}

fn sign(p: &Palette, kind: Option<Kind>) -> impl IntoElement {
    let (s, c) = match kind {
        Some(Kind::Del) => ("−", p.danger),
        Some(Kind::Add) => ("+", p.success),
        _ => ("", p.text),
    };
    div().flex_none().w(px(SIGN)).text_color(hsla(c)).child(s)
}

fn code(p: &Palette, text: &str, kind: Kind, emphasis: Option<Range<usize>>) -> impl IntoElement {
    let bg = match kind {
        Kind::Del => p.diff_del_emphasis,
        _ => p.diff_add_emphasis,
    };
    let highlights = emphasis.filter(|r| !r.is_empty()).map(|r| {
        (
            r,
            HighlightStyle {
                background_color: Some(hsla(bg)),
                ..Default::default()
            },
        )
    });
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(hsla(p.text))
        .child(StyledText::new(SharedString::from(text.to_string())).with_highlights(highlights))
}

impl Render for DiffView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.palette();
        let view = cx.entity();
        let count = self.row_count();
        let layout = self.layout;
        let bands: Vec<Band> = (0..self.diff.hunks.len())
            .map(|h| Band {
                rows: self.band(h),
                label: self.diff.hunks[h].label(&self.diff.rows).into(),
                header: self.diff.hunks[h].header().into(),
                viewed: self.viewed[h],
            })
            .collect();
        let list = uniform_list("diff-rows", count, move |range, _, cx| {
            let this = view.read(cx);
            let p = *cx.palette();
            range
                .map(|i| match this.layout {
                    Layout::Unified => {
                        let row = &this.diff.rows[i];
                        div()
                            .flex()
                            .w_full()
                            .h(px(ROW))
                            .bg(row_bg(&p, Some(row.kind)))
                            .child(band_cell(&p, row.hunk, &this.viewed))
                            .child(number(&p, row.old))
                            .child(number(&p, row.new))
                            .child(sign(&p, Some(row.kind)))
                            .child(code(&p, &row.text, row.kind, this.emphasis[i].clone()))
                            .into_any_element()
                    }
                    Layout::Split => {
                        let s = &this.split[i];
                        let side = |ix: Option<usize>, left: bool| {
                            let row = ix.map(|ix| &this.diff.rows[ix]);
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .h_full()
                                .bg(row_bg(&p, row.map(|r| r.kind)))
                                .child(number(
                                    &p,
                                    row.and_then(|r| if left { r.old } else { r.new }),
                                ))
                                .child(sign(
                                    &p,
                                    row.map(|r| r.kind).filter(|k| *k != Kind::Context),
                                ))
                                .children(row.map(|r| {
                                    code(
                                        &p,
                                        &r.text,
                                        r.kind,
                                        ix.and_then(|ix| this.split_emphasis[ix].clone()),
                                    )
                                }))
                        };
                        div()
                            .flex()
                            .w_full()
                            .h(px(ROW))
                            .child(band_cell(&p, s.hunk, &this.viewed))
                            .child(side(s.left, true))
                            .child(div().flex_none().w(px(1.0)).h_full().bg(hsla(p.border)))
                            .child(side(s.right, false))
                            .into_any_element()
                    }
                })
                .collect::<Vec<_>>()
        })
        .with_decoration(Gutter {
            view: cx.entity().downgrade(),
            bands,
        })
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .id(SharedString::from(match layout {
                Layout::Unified => "diff-unified",
                Layout::Split => "diff-split",
            }))
            .size_full()
            .font(mono(weight::REGULAR))
            .text_size(px(text::MONO_MIN))
            .line_height(px(line::body(text::MONO_MIN)))
            .bg(hsla(p.surface_raised))
            .border_1()
            .border_color(hsla(p.border))
            .rounded(px(radius::MD))
            .overflow_hidden()
            .child(list)
    }
}

struct Band {
    rows: Range<usize>,
    label: SharedString,
    header: SharedString,
    viewed: bool,
}

/// The checkbox and "+" at the top of each hunk's band, drawn over the list. They stick to the
/// top of the viewport while the hunk scrolls past, and are pushed up by the hunk's end.
struct Gutter {
    view: WeakEntity<DiffView>,
    bands: Vec<Band>,
}

/// Checkbox + comment button, stacked.
const CONTROLS: f32 = 2.0 * GUTTER;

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
        if std::env::var_os("LIEVRE_DEBUG").is_some() {
            eprintln!("gutter visible={visible:?} scroll={scroll:?} h={h} bounds={bounds:?}");
        }
        // GPUI hands the decoration the list's bounds already moved by the scroll offset, so
        // the layer is laid out in content coordinates: row i is at i * h, and the viewport's
        // top edge is at `offset`.
        let mut layer = div()
            .relative()
            .w(bounds.size.width)
            .h(px(count as f32 * h));
        for (i, band) in self.bands.iter().enumerate() {
            if band.rows.end <= visible.start || band.rows.start >= visible.end {
                continue;
            }
            let top = band.rows.start as f32 * h;
            let bottom = band.rows.end as f32 * h;
            // sticky: pinned to the viewport's top, never past the band's end (unless the
            // band is shorter than the controls).
            let y = top.max(offset).min((bottom - CONTROLS).max(top));
            let view = self.view.clone();
            let toggle = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.viewed[i] = !this.viewed[i];
                    cx.notify();
                })
                .ok();
            };
            let header = band.header.clone();
            layer = layer.child(
                div()
                    .absolute()
                    .top(px(y))
                    .left_0()
                    .w(px(GUTTER))
                    .flex()
                    .flex_col()
                    .child(checkbox(
                        &p,
                        i,
                        band.viewed,
                        band.label.clone(),
                        header,
                        toggle,
                    ))
                    .child(comment_button(&p, i)),
            );
        }
        layer.into_any_element()
    }
}

/// L10: a checkbox with no visible label. 16px box inside a 24px target; the name carries the
/// range, the tooltip carries the @@ line.
fn checkbox(
    p: &Palette,
    i: usize,
    checked: bool,
    label: SharedString,
    header: SharedString,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let box_ = div()
        .size(px(16.0))
        .rounded(px(radius::SM))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .font(sans(weight::BOLD))
        .text_size(px(12.0))
        .line_height(px(16.0));
    let box_ = if checked {
        box_.bg(hsla(p.accent))
            .border_color(hsla(p.accent))
            .text_color(hsla(p.on_accent))
            .child("✓")
    } else {
        box_.bg(hsla(p.surface_raised))
            .border_color(hsla(p.border_strong))
    };
    div()
        .id(("hunk-check", i))
        .role(gpui::Role::CheckBox)
        .aria_label(label)
        .aria_toggled(if checked {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .focusable()
        .size(px(GUTTER))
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
        .on_click(on_click)
        .tooltip(move |_, cx| cx.new(|_| Tip(header.clone())).into())
        .child(box_)
}

fn comment_button(p: &Palette, i: usize) -> impl IntoElement {
    div()
        .id(("hunk-comment", i))
        .role(gpui::Role::Button)
        .aria_label("コメント")
        .focusable()
        .size(px(GUTTER))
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

struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.palette();
        div()
            .px(px(space::S2))
            .py(px(space::S1))
            .rounded(px(radius::SM))
            .bg(hsla(p.text))
            .text_color(hsla(p.surface))
            .font(mono(weight::REGULAR))
            .text_size(px(text::MONO_MIN))
            .child(self.0.clone())
    }
}

/// L9: the 1列|左右 switch.
pub fn layout_switch(view: Entity<DiffView>, cx: &App) -> impl IntoElement {
    let p = *cx.palette();
    let current = view.read(cx).layout;
    // Ids carry the view, so two switches on one page keep separate hover and focus state.
    let key = view.entity_id();
    let item = |label: &'static str, layout: Layout| {
        let selected = current == layout;
        let view = view.clone();
        div()
            .id(SharedString::from(format!("{label}-{key}")))
            .role(gpui::Role::RadioButton)
            .aria_label(label)
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .focusable()
            .px(px(12.0))
            .h(px(32.0 - 2.0))
            .flex()
            .items_center()
            .rounded(px(radius::SM))
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .font(sans(if selected {
                weight::BOLD
            } else {
                weight::REGULAR
            }))
            .text_size(px(text::MD))
            .text_color(hsla(if selected { p.text } else { p.muted }))
            .when(selected, |el| {
                el.bg(hsla(p.surface_raised))
                    .border_color(hsla(p.border_strong))
            })
            .focus_visible(move |s| s.border_color(hsla(p.focus)))
            .on_click(move |_, _, cx| {
                view.update(cx, |this, cx| {
                    this.layout = layout;
                    cx.notify();
                })
            })
            .child(label)
    };
    div()
        .id(SharedString::from(format!("layout-switch-{key}")))
        .role(gpui::Role::RadioGroup)
        .aria_label("見せ方")
        .flex()
        .p(px(1.0))
        .gap(px(2.0))
        .rounded(px(radius::MD))
        .bg(hsla(p.surface_sunken))
        .child(item("1列", Layout::Unified))
        .child(item("左右", Layout::Split))
}
