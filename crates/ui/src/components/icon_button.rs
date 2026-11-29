//! 24 px ghost icon buttons (rail and card actions), on the foundation's `Button`. An icon has no
//! words: give each one a name with `.tooltip_with_shortcut` or `.accessibility_label`.
//! Props: id, icon name.
//! States: rest, hover (background fades in at `fast`), pressed, keyboard-focus ring; tab stop.
//! Entry points: `icon_btn`, `card_btn`.
use super::focus::FocusExt as _;
use super::hover_fade::{HoverFade, hover_fade};
use super::icon::icon;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, px};
use gpui_base::Button;

/// 24 px ghost icon button used inside cards.
pub fn card_btn(id: impl Into<gpui::ElementId>, name: &str, cx: &App) -> Button {
    icon_btn(id, name, cx)
}

/// 24 px ghost icon button (hover background, no layout shift). Add `.on_click` / `.tooltip` at the call site.
pub fn icon_btn(id: impl Into<gpui::ElementId>, name: &str, cx: &App) -> Button {
    let t = theme(cx);
    Button::new(id)
        .line_height(gpui::phi())
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .relative()
        .child(hover_fade(HoverFade {
            hover: t.colors.row_hover,
            pressed: None,
            radius: px(12.),
        }))
        .ring_rounded(px(12.), cx)
        .child(icon(name, 16., t.colors.text_tertiary))
}
