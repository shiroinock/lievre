//! Button and Badge, after .lv-button and .lv-badge in lievre.css.
use gpui::{
    App, Bounds, ClickEvent, Div, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, RenderOnce, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{ActiveTheme, hsla, sans};
use crate::core::line;
use crate::tokens::{radius, space, text, weight};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// `--lv-control-height` (40px comfortable, 32px compact).
    Md,
    /// 32px, padding 0 12px, `--lv-text-sm` (13px), as `.lv-button--sm`.
    Sm,
}

impl Size {
    /// `--lv-text-md` (14px) for `Md`, `--lv-text-sm` (13px) for `Sm`.
    pub fn font_size(&self) -> f32 {
        match self {
            Size::Md => text::MD,
            Size::Sm => text::SM,
        }
    }
}

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    variant: Variant,
    size: Size,
    compact_label: bool,
    disabled: bool,
    /// Draws the focus ring as if focused (for captures). Real focus uses focus_visible.
    show_focus: bool,
    on_click: Option<OnClick>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: Variant::Secondary,
            size: Size::Md,
            compact_label: false,
            disabled: false,
            show_focus: false,
            on_click: None,
        }
    }
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
    pub(super) fn compact_label(mut self) -> Self {
        self.compact_label = true;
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
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let p = theme.palette();
        let (height, pad_x, font_size) = match (self.compact_label, self.size) {
            (true, _) => (space::S6, space::S2, text::SM),
            (false, Size::Md) => (
                theme.density.control_height,
                theme.density.control_padding[1],
                self.size.font_size(),
            ),
            (false, Size::Sm) => (32.0, 12.0, self.size.font_size()),
        };
        let (bg, border, fg, hover) = if self.disabled {
            (p.surface_sunken, p.border, p.muted, p.surface_sunken)
        } else {
            match self.variant {
                Variant::Primary => (p.accent, p.accent, p.on_accent, p.accent_hover),
                Variant::Secondary => (p.surface_raised, p.border_strong, p.text, p.surface_sunken),
                Variant::Ghost => (
                    Default::default(),
                    Default::default(),
                    p.muted,
                    p.surface_sunken,
                ),
                // lievre.css: color-mix(in srgb, var(--lv-danger) 86%, var(--lv-text)).
                Variant::Danger => (p.danger, p.danger, p.on_danger, p.danger.mix(p.text, 0.86)),
            }
        };
        let transparent = matches!(self.variant, Variant::Ghost) && !self.disabled;
        let focus = hsla(p.focus);
        // outline: 2px solid focus; outline-offset: 2px. GPUI has no outline, so the focusable
        // element is a ring box 4px larger than the button with a 2px border, shown only for
        // keyboard focus (focus_visible), and the 2px gap inside it stays transparent.
        let group: SharedString = format!("button-{:?}", self.id).into();
        let ring = div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .group(group.clone())
            .when(!self.disabled, |ring| ring.focusable().tab_stop(true))
            .p(px(2.0))
            .m(px(-4.0))
            .rounded(px(radius::MD + 4.0))
            .border_2()
            .border_color(gpui::transparent_black())
            .focus_visible(move |s| s.border_color(focus))
            .when(self.show_focus, |ring| ring.border_color(focus))
            .when(self.compact_label, |ring| ring.min_w_0())
            .when(!self.disabled, |b| b.cursor_pointer())
            .when_some(self.on_click.filter(|_| !self.disabled), |b, f| {
                b.on_click(move |e, w, cx| f(e, w, cx))
            });
        let button = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(space::S2))
            .min_w(px(24.0))
            .h(px(height))
            .px(px(pad_x))
            .rounded(px(radius::MD))
            .border_1()
            .font(sans(weight::BOLD))
            .text_size(px(font_size))
            .line_height(px(line::tight(font_size)))
            .when(!transparent, |b| b.bg(hsla(bg)).border_color(hsla(border)))
            .when(transparent, |b| b.border_color(gpui::transparent_black()))
            .text_color(hsla(fg))
            .when(!self.disabled, |b| {
                b.group_hover(group, move |s| s.bg(hsla(hover)))
            })
            .when(self.compact_label, |b| b.min_w_0().overflow_hidden())
            .child(if self.compact_label {
                div()
                    .min_w_0()
                    .truncate()
                    .child(self.label)
                    .into_any_element()
            } else {
                self.label.into_any_element()
            });
        ButtonElement {
            inner: ring.child(button),
            disabled: self.disabled,
        }
    }
}

// Div の読み上げ設定には disabled がないので、同じ枠のノードに状態を足す。
struct ButtonElement {
    inner: Stateful<Div>,
    disabled: bool,
}

impl Element for ButtonElement {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.inner)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn a11y_role(&self) -> Option<gpui::Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.inner.write_a11y_info(node);
        if self.disabled {
            node.set_disabled();
        }
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .paint(id, inspector, bounds, layout, prepaint, window, cx);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Success,
    Danger,
    Info,
}

/// A small label (`.lv-badge`): 12px, 20px line, padding 0 8px.
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    tone: Tone,
    truncate: bool,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::Neutral,
            truncate: false,
        }
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    pub(super) fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        let (fg, bg) = match self.tone {
            Tone::Neutral => (p.muted, p.surface_sunken),
            Tone::Success => (p.success, p.success_soft),
            Tone::Danger => (p.danger, p.danger_soft),
            Tone::Info => (p.info, p.info_soft),
        };
        div()
            .when(self.truncate, |b| b.min_w_0().truncate())
            .when(!self.truncate, |b| b.flex_none())
            .px(px(space::S2))
            .rounded(px(radius::SM))
            .bg(hsla(bg))
            .text_color(hsla(fg))
            .font(sans(weight::BOLD))
            .text_size(px(text::XS))
            .line_height(px(20.0))
            .whitespace_nowrap()
            .child(self.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_follow_lievre_css() {
        // .lv-button: var(--lv-text-md); .lv-button--sm: var(--lv-text-sm).
        assert_eq!(Size::Md.font_size(), 14.0);
        assert_eq!(Size::Sm.font_size(), 13.0);
        assert_eq!(line::tight(Size::Sm.font_size()), 20.0);
    }

    #[test]
    fn disabled_button_exposes_its_state_and_label() {
        use crate::core::theme::{Mode, Theme};
        use crate::tokens::SCHEMES;
        use crate::ui::LievreTheme;

        let mut app = gpui::TestApp::new();
        app.update(|cx| cx.set_global(LievreTheme(Theme::new(SCHEMES[0].clone(), Mode::Paper))));
        app.open_window(|_, _| gpui::Empty).update(|_, window, cx| {
            for disabled in [false, true] {
                let mut rendered = Button::new("send", "送る")
                    .disabled(disabled)
                    .render(window, cx)
                    .into_any_element();
                let element = rendered.downcast_mut::<ButtonElement>().unwrap();
                let mut node = gpui::accesskit::Node::new(element.a11y_role().unwrap());
                element.write_a11y_info(&mut node);
                assert_eq!(node.role(), gpui::Role::Button);
                assert_eq!(node.label(), Some("送る"));
                assert_eq!(node.is_disabled(), disabled);
            }
        });
    }
}
