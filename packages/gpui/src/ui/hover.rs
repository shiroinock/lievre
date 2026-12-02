//! コードの上で変わった位置だけを持ち主に知らせる。
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Context, DispatchPhase, Entity, Hitbox, HitboxBehavior, IntoElement, MouseDownEvent,
    MouseExitEvent, MouseMoveEvent, Pixels, Point, ScrollEvent, Styled, StyledText, TextLayout,
    canvas,
};

use crate::core::code::{Position, Tabs};

enum Change<T> {
    Hovered(T),
    Ended,
}

fn change<T: Copy + Eq>(previous: &mut Option<T>, next: Option<T>) -> Option<Change<T>> {
    if *previous == next {
        return None;
    }
    *previous = next;
    Some(next.map_or(Change::Ended, Change::Hovered))
}

struct Line<T> {
    hitbox: Hitbox,
    layout: TextLayout,
    tabs: Tabs,
    row: usize,
    column: T,
}

/// 描いたフレームの行と、そのフレームがマウスの位置を読むための口。
pub(super) struct Targets<T>(Rc<RefCell<Vec<Line<T>>>>);

impl<T> Clone for Targets<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Copy + 'static> Targets<T> {
    pub(super) fn new() -> Self {
        Self(Rc::default())
    }

    /// 文字欄の背景に置く。リストと欄の切り取りを受けた hitbox で、スクロールで隠れた字を除く。
    pub(super) fn line(
        &self,
        column: T,
        row: usize,
        styled: &StyledText,
        tabs: &Tabs,
    ) -> impl IntoElement + use<T> {
        let targets = self.clone();
        let layout = styled.layout().clone();
        let tabs = tabs.clone();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, _, _| {
                targets.0.borrow_mut().push(Line {
                    hitbox,
                    layout,
                    tabs,
                    row,
                    column,
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// capture で受け、行の無い場所や窓の外への移動も同じ口で扱う。
    pub(super) fn listener<V: 'static>(
        &self,
        view: Entity<V>,
        update: fn(&mut V, Option<(T, Position)>, Point<Pixels>, &mut Context<V>),
    ) -> impl IntoElement + use<T, V> {
        let targets = self.clone();
        let view = view.downgrade();
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let moved = view.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let next = if event.pressed_button.is_none() && !cx.has_active_drag() {
                        targets.0.borrow().iter().find_map(|line| {
                            if !line.hitbox.is_hovered(window) {
                                return None;
                            }
                            let byte = line.layout.index_for_position(event.position).ok()?;
                            Some((line.column, Position::new(line.row, line.tabs.source(byte))))
                        })
                    } else {
                        None
                    };
                    moved
                        .update(cx, |view, cx| update(view, next, event.position, cx))
                        .ok();
                });
                let pressed = view.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        pressed
                            .update(cx, |view, cx| update(view, None, event.position, cx))
                            .ok();
                    }
                });
                let scrolled = view.clone();
                window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        scrolled
                            .update(cx, |view, cx| update(view, None, event.position, cx))
                            .ok();
                    }
                });
                window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        view.update(cx, |view, cx| update(view, None, Point::default(), cx))
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
}

pub(super) fn emit<V, T, E>(
    cx: &mut Context<V>,
    previous: &mut Option<T>,
    next: Option<T>,
    hovered: impl FnOnce(T) -> E,
    ended: E,
) where
    V: gpui::EventEmitter<E>,
    T: Copy + Eq,
    E: 'static,
{
    match change(previous, next) {
        Some(Change::Hovered(position)) => cx.emit(hovered(position)),
        Some(Change::Ended) => cx.emit(ended),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::diff::Side;

    #[test]
    fn emits_only_when_the_source_position_or_column_changes() {
        let mut previous = None;
        let position = Position::new(12, 3);
        let left = Some((Side::Left, position));
        let right = Some((Side::Right, position));
        assert!(change(&mut previous, None).is_none());
        assert!(
            matches!(change(&mut previous, left), Some(Change::Hovered(at)) if Some(at) == left)
        );
        assert!(change(&mut previous, left).is_none());
        assert!(
            matches!(change(&mut previous, right), Some(Change::Hovered(at)) if Some(at) == right)
        );
        let next_byte = Some((Side::Right, Position::new(12, 4)));
        assert!(
            matches!(change(&mut previous, next_byte), Some(Change::Hovered(at)) if Some(at) == next_byte)
        );
        assert!(matches!(change(&mut previous, None), Some(Change::Ended)));
        assert!(change(&mut previous, None).is_none());
    }
}
