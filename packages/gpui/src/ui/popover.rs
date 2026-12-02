//! 窓の座標に重ねる浮き出し。
use gpui::{
    Anchor, AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement,
    Pixels, Point, RenderOnce, StatefulInteractiveElement, Styled, Window, anchored, deferred, div,
    point, px, size,
};

use super::{ActiveTheme, hsla};
use crate::tokens::{radius, space};

/** 窓の座標の点のそばに内容を表示する浮き出し。表示と終了のタイミングは持ち主が決める。 */
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    target: Point<Pixels>,
    children: Vec<AnyElement>,
}

impl Popover {
    /** 浮き出しを識別する ID を指定する。 */
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            target: Point::default(),
            children: Vec::new(),
        }
    }

    /** 浮き出しを置く基準の点を窓の座標で指定する。 */
    pub fn at(mut self, target: Point<Pixels>) -> Self {
        self.target = target;
        self
    }
}

impl ParentElement for Popover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        let viewport = window.viewport_size();
        let target = Bounds::new(self.target, size(px(0.0), px(0.0)));
        deferred(
            anchored()
                .attach(target, Anchor::BottomRight)
                .offset(point(px(space::S2), px(space::S2)))
                .child(
                    div()
                        .id(self.id)
                        .max_w(viewport.width.min(px(480.0)))
                        .max_h(viewport.height.min(px(320.0)))
                        .overflow_y_scroll()
                        .p(px(space::S3))
                        .rounded(px(radius::MD))
                        .border_1()
                        .border_color(hsla(p.border))
                        .bg(hsla(p.surface_raised))
                        .text_color(hsla(p.text))
                        .children(self.children),
                ),
        )
        .with_priority(1)
    }
}

#[cfg(test)]
mod tests {
    use crate::{core::color::contrast, tokens::SCHEMES};

    #[test]
    fn text_is_readable_on_the_popover() {
        for scheme in SCHEMES {
            for p in [&scheme.paper, &scheme.ink] {
                assert!(contrast(p.text, p.surface_raised) > 4.5);
                assert!(contrast(p.muted, p.surface_raised) > 4.5);
            }
        }
    }
}
