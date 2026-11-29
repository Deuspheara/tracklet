//! The properties rail of the issue, project and cycle pages: its width, dragged from its left
//! edge and shared by all three. A double click puts the usual width back.
//!
//! Owns: `rail_resize_handle`, `wire_rail_resize` (root-level moves while dragging).
//! States of the handle: rest, hover, dragged.
use super::*;
use gpui::{Div, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Stateful};

impl Tracklet {
    /// The handle to lay over the left edge of a rail (its parent is `relative`).
    pub(crate) fn rail_resize_handle(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let dragged = self.nav.rail_drag.is_some();
        div()
            .id("rail-resize")
            .absolute()
            .top_0()
            .left_0()
            .h_full()
            .w(px(6.))
            .cursor_col_resize()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("rail-resize".to_string()))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    if e.click_count >= 2 {
                        this.nav.rail_drag = None;
                        this.nav.set_rail_w(metrics::PROPS_W);
                    } else {
                        let width = match this.detail {
                            Some(_) => this.issue_rail_width(),
                            None => this.nav.rail_w,
                        };
                        let from = (f32::from(e.position.x), width);
                        this.nav.rail_drag = Some(from);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            // The hover fill goes inside: it would unpin the handle itself.
            .child(
                div()
                    .size_full()
                    .flex()
                    .hover_bg(t.colors.row_hover, px(0.))
                    .child(
                        div()
                            .w(px(1.))
                            .h_full()
                            .when(dragged, |d| d.bg(t.colors.accent)),
                    ),
            )
            .into_any_element()
    }

    /// Follow the pointer while the handle is held: dragging left widens the rail.
    pub(crate) fn wire_rail_resize(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
            let Some((x, width)) = this.nav.rail_drag else {
                return;
            };
            if e.pressed_button != Some(MouseButton::Left) {
                this.nav.rail_drag = None;
            } else {
                this.nav.set_rail_w(width + x - f32::from(e.position.x));
            }
            cx.notify();
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                if this.nav.rail_drag.take().is_some() {
                    cx.notify();
                }
            }),
        )
    }

    /// The issue's properties: as wide as dragged; before that a third of the page, within the
    /// rail's limits.
    pub(crate) fn issue_rail_width(&self) -> f32 {
        if self.nav.rail_w != metrics::PROPS_W {
            return self.nav.rail_w;
        }
        let page = self.nav.win_w - self.nav.sidebar_width_now() - metrics::INSET;
        (page * 0.34).clamp(metrics::PROPS_W, crate::services::window_state::RAIL_MAX)
    }
}
