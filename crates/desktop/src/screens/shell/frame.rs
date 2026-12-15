//! Sidebar frame: animated width (collapse/expand over `motion::SLOW`) and the drag-to-resize handle.
//!
//! Owns: `render_sidebar_frame`, `wire_sidebar_resize` (root-level mouse move/up while dragging).
//! Entry points: called from the root view. Width limits 200-360 px, double click resets to 244.
use super::*;
use gpui::{Div, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Stateful};

impl Tracklet {
    /// The sidebar inside a clipping frame of the current (animated) width; `None` when fully collapsed.
    pub(crate) fn render_sidebar_frame(
        &mut self,
        sidebar: AnyElement,
        resizable: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.nav.animating() {
            window.request_animation_frame();
        }
        // Settings (not resizable) keep a 48 px icon rail when collapsed, with no tween.
        let settings_rail = !resizable && self.nav.sidebar_collapsed;
        if !resizable {
            self.nav.sidebar_anim = None;
        }
        let w = if settings_rail {
            crate::screens::settings::SETTINGS_RAIL_W
        } else {
            self.nav.sidebar_width_now()
        };
        if w <= 0.5 {
            return None;
        }
        let t = theme(cx);
        let resizing = self.nav.resizing;
        let settled = self.nav.sidebar_anim.is_none();
        let handle = (resizable && settled).then(|| {
            div()
                .id("sidebar-resize")
                .absolute()
                .top_0()
                .right_0()
                .h_full()
                .w(px(6.))
                .flex()
                .justify_end()
                .cursor_col_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, e: &MouseDownEvent, _, cx| {
                        if e.click_count >= 2 {
                            this.nav.resizing = false;
                            this.reset_sidebar_width(cx);
                        } else {
                            this.nav.resizing = true;
                            cx.notify();
                        }
                    }),
                )
                .child(
                    div()
                        .w(px(1.))
                        .h_full()
                        .when(resizing, |d| d.bg(t.colors.accent))
                        .when(!resizing, |d| d.hover(|s| s.bg(t.colors.border_strong))),
                )
                .hover(|s| s.bg(t.colors.row_hover))
        });
        Some(
            div()
                .id("sidebar-frame")
                .relative()
                .h_full()
                .flex_none()
                .w(px(w))
                .overflow_hidden()
                .child(sidebar)
                .children(handle)
                .into_any_element(),
        )
    }

    /// Root-level handlers that follow the pointer while the resize handle is held.
    pub(crate) fn wire_sidebar_resize(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
            if !this.nav.resizing {
                return;
            }
            if e.pressed_button != Some(MouseButton::Left) {
                this.nav.resizing = false;
                cx.notify();
                return;
            }
            this.set_sidebar_width(f32::from(e.position.x), cx);
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                if this.nav.resizing {
                    this.nav.resizing = false;
                    cx.notify();
                }
            }),
        )
    }
}
