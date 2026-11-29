//! Popover panel shell and anchor-below helper. Floating, entering and leaving are
//! `anchored_popover`'s.
//! Props: width.
//! States: rest. Up / Down arrows move focus between focusable entries.
//! Entry points: `popover_shell`, `below`.
use super::focus::arrow_nav;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Bounds, Div, Pixels, div, point, px};

/// Popover panel: 8 radius, popover bg, 1px outline, popover shadow.
pub fn popover_shell(w: f32, cx: &App) -> Div {
    let t = theme(cx);
    // Up / Down move focus between focusable entries (menu items) when nothing else took the key.
    arrow_nav(div(), false)
        .w(px(w))
        .flex()
        .flex_col()
        .p(px(4.))
        .rounded(t.radii.lg)
        .bg(t.colors.popover)
        .border_1()
        .border_color(t.colors.border_strong)
        .shadow_lg()
}

/// Anchor point (window space) a popover should use under `bounds`: left edges aligned, 4px gap.
pub fn below(bounds: Bounds<Pixels>) -> gpui::Point<Pixels> {
    point(bounds.left(), bounds.bottom() + px(4.))
}
