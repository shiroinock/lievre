//! Checkbox (`.lv-check-field` / `.lv-checkbox` in lievre.css) and GutterCheckbox (hunk-review#1
//! L10): the same states (off, on, disabled) and colors, one with a visible label and one with
//! only a name for screen readers, small enough for the hunk gutter.
use gpui::{
    App, ElementId, Hsla, InteractiveElement, IntoElement, LineCap, LineJoin, ParentElement,
    PathBuilder, PathStyle, RenderOnce, SharedString, StatefulInteractiveElement, StrokeOptions,
    Styled, Window, canvas, div, point, prelude::FluentBuilder, px,
};

use super::{ActiveTheme, hsla, mono, sans};
use crate::core::line;
use crate::tokens::{Palette, radius, space, text, weight};

/// The box of Checkbox (`.lv-checkbox`: 20px).
pub const BOX: f32 = 20.0;
/// The box of GutterCheckbox, inside its target.
pub const GUTTER_BOX: f32 = 16.0;
/// What GutterCheckbox answers clicks on: 24×24 (WCAG 2.5.8), wider than the box.
pub const GUTTER_TARGET: f32 = 24.0;

/// Read after the name and state of a disabled box: AccessKit's disabled state has no setter
/// in gpui's element API, so it is said in words.
const DISABLED: &str = "押せない";

type OnToggle = Box<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// The colors of the box: (background, border, mark), as `.lv-checkbox`. "On" is always the
/// accent. Disabled keeps the same colors, as the React side does: the label turns muted, and
/// the box stops answering (no hover, no focus, no click).
fn box_colors(p: &Palette, checked: bool) -> (Hsla, Hsla, Option<Hsla>) {
    if checked {
        (hsla(p.accent), hsla(p.accent), Some(hsla(p.on_accent)))
    } else {
        (hsla(p.surface_raised), hsla(p.border_strong), None)
    }
}

/// The check mark of lucide's Check (`M20 6 9 17l-5-5` on 24), stroked at 3/24 of `size`, as
/// the React side draws it at 14px with strokeWidth 3. Painted, so no icon font is needed.
fn mark(size: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let k = size / 24.0;
            let at =
                |x: f32, y: f32| point(bounds.origin.x + px(x * k), bounds.origin.y + px(y * k));
            let mut path =
                PathBuilder::stroke(px(3.0 * k)).with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: 3.0 * k,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                }));
            path.move_to(at(20.0, 6.0));
            path.line_to(at(9.0, 17.0));
            path.line_to(at(4.0, 12.0));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(size))
}

fn toggled(checked: bool) -> gpui::Toggled {
    if checked {
        gpui::Toggled::True
    } else {
        gpui::Toggled::False
    }
}

/// The state is the caller's (controlled, as `checked` on the React side): `on_toggle` hands
/// over the new state, and the caller draws again with it.
///
/// One on/off choice with a visible label. The box sits on the centre of the label's first line
/// (DESIGN.md「余白と配置」5); the label also toggles it, as `<label htmlFor>` does.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: SharedString,
    checked: bool,
    disabled: bool,
    /// Draws the focus ring as if focused (for captures). Real focus uses focus_visible.
    show_focus: bool,
    on_toggle: Option<OnToggle>,
}

impl Checkbox {
    /// `label` is shown and is also the name screen readers read.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            checked: false,
            disabled: false,
            show_focus: false,
            on_toggle: None,
        }
    }
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn show_focus(mut self) -> Self {
        self.show_focus = true;
        self
    }
    /// Called with the new state when the box or the label is clicked (or Space / Enter).
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = *cx.palette();
        let lh = line::body(text::MD);
        let (bg, border, mark_color) = box_colors(&p, self.checked);
        let group: SharedString = format!("checkbox-{:?}", self.id).into();
        let toggle = self
            .on_toggle
            .filter(|_| !self.disabled)
            .map(std::rc::Rc::new);
        let next = !self.checked;
        let focus = hsla(p.focus);
        // outline: 2px solid focus, offset 2px, as Button: a ring 4px larger than the box.
        let ring = div()
            .id(self.id.clone())
            .role(gpui::Role::CheckBox)
            .aria_label(self.label.clone())
            .aria_toggled(toggled(self.checked))
            .group(group.clone())
            .when(!self.disabled, |ring| {
                ring.focusable().tab_stop(true).cursor_pointer()
            })
            .when(self.disabled, |ring| {
                ring.aria_description(DISABLED)
                    .cursor(gpui::CursorStyle::OperationNotAllowed)
            })
            .flex_none()
            .p(px(2.0))
            .m(px(-4.0))
            .rounded(px(radius::SM + 4.0))
            .border_2()
            .border_color(gpui::transparent_black())
            .focus_visible(move |s| s.border_color(focus))
            .when(self.show_focus, |ring| ring.border_color(focus))
            .when_some(toggle.clone(), |ring, f| {
                ring.on_click(move |_, window, cx| f(next, window, cx))
            })
            .child(
                div()
                    .size(px(BOX))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(radius::SM))
                    .border_1()
                    .bg(bg)
                    .border_color(border)
                    .when(!self.disabled && !self.checked, |b| {
                        b.group_hover(group, move |s| s.border_color(hsla(p.text)))
                    })
                    .when_some(mark_color, |b, color| b.child(mark(14.0, color))),
            );
        let label = div()
            .id((self.id, "label"))
            .flex_1()
            .min_w_0()
            .text_color(hsla(if self.disabled { p.muted } else { p.text }))
            .when(!self.disabled, |l| l.cursor_pointer())
            .when(self.disabled, |l| {
                l.cursor(gpui::CursorStyle::OperationNotAllowed)
            })
            .when_some(toggle, |l, f| {
                l.on_click(move |_, window, cx| f(next, window, cx))
            })
            .child(self.label);
        div()
            .flex()
            .items_start()
            .gap(px(space::S2))
            .font(sans(weight::REGULAR))
            .text_size(px(text::MD))
            .line_height(px(lh))
            // margin-top: calc((1lh − 20px) / 2).
            .child(div().flex_none().mt(px((lh - BOX) / 2.0)).child(ring))
            .child(label)
    }
}

/// L10: a checkbox with no visible label, for the hunk gutter. A 16px box inside a 24×24 target.
/// The name is required (screen readers read it, e.g. the hunk's range); the tooltip is optional.
#[derive(IntoElement)]
pub struct GutterCheckbox {
    id: ElementId,
    label: SharedString,
    tooltip: Option<SharedString>,
    checked: bool,
    disabled: bool,
    show_focus: bool,
    on_toggle: Option<OnToggle>,
}

impl GutterCheckbox {
    /// `label` is the name screen readers read; it is never shown. It must not be empty.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        assert!(
            !label.trim().is_empty(),
            "GutterCheckbox には読み上げの名前（label）が要る"
        );
        Self {
            id: id.into(),
            label,
            tooltip: None,
            checked: false,
            disabled: false,
            show_focus: false,
            on_toggle: None,
        }
    }
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn show_focus(mut self) -> Self {
        self.show_focus = true;
        self
    }
    /// Shown on hover, in the mono face (the hunk's `@@` line).
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }
}

impl RenderOnce for GutterCheckbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = *cx.palette();
        let (bg, border, mark_color) = box_colors(&p, self.checked);
        let group: SharedString = format!("gutter-checkbox-{:?}", self.id).into();
        let next = !self.checked;
        let focus = hsla(p.focus);
        div()
            .id(self.id)
            .role(gpui::Role::CheckBox)
            .aria_label(self.label)
            .aria_toggled(toggled(self.checked))
            .group(group.clone())
            .when(!self.disabled, |t| {
                t.focusable().tab_stop(true).cursor_pointer()
            })
            .when(self.disabled, |t| {
                t.aria_description(DISABLED)
                    .cursor(gpui::CursorStyle::OperationNotAllowed)
            })
            .flex_none()
            .size(px(GUTTER_TARGET))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::SM))
            .border_2()
            .border_color(gpui::transparent_black())
            .focus_visible(move |s| s.border_color(focus))
            .when(self.show_focus, |t| t.border_color(focus))
            .when_some(self.on_toggle.filter(|_| !self.disabled), |t, f| {
                t.on_click(move |_, window, cx| f(next, window, cx))
            })
            .when_some(self.tooltip, |t, tip| {
                t.tooltip(move |_, cx| {
                    let tip = tip.clone();
                    gpui::AppContext::new(cx, |_| Tip(tip)).into()
                })
            })
            .child(
                div()
                    .size(px(GUTTER_BOX))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(radius::SM))
                    .border_1()
                    .bg(bg)
                    .border_color(border)
                    .when(!self.disabled && !self.checked, |b| {
                        b.group_hover(group, move |s| s.border_color(hsla(p.text)))
                    })
                    .when_some(mark_color, |b, color| b.child(mark(12.0, color))),
            )
    }
}

/// The tooltip of GutterCheckbox (and the other gutter controls).
pub struct Tip(pub SharedString);

impl gpui::Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::color::contrast;
    use crate::tokens::SCHEMES;

    #[test]
    fn the_box_sits_on_the_first_line() {
        // .lv-check-field: 14px on a 24px line; the 20px box is 2px down.
        assert_eq!((line::body(text::MD) - BOX) / 2.0, 2.0);
        assert!(GUTTER_TARGET >= 24.0 && GUTTER_TARGET > GUTTER_BOX);
    }

    #[test]
    fn the_mark_and_the_edge_are_seen() {
        // WCAG 1.4.11: the mark on the "on" fill, and the edge of the "off" box, at 3:1.
        for scheme in SCHEMES {
            for p in [&scheme.paper, &scheme.ink] {
                assert!(contrast(p.on_accent, p.accent) >= 3.0, "{}", scheme.name);
                assert!(
                    contrast(p.border_strong, p.surface_raised) >= 3.0,
                    "{}",
                    scheme.name
                );
            }
        }
    }

    #[test]
    #[should_panic(expected = "読み上げの名前")]
    fn a_gutter_checkbox_needs_a_name() {
        GutterCheckbox::new("c", " ");
    }
}
