//! 24 px ghost icon buttons (rail and card actions), on the foundation's `Button`. An icon has no
//! words: give each one a name with `.tooltip_with_shortcut` or `.accessibility_label`.
//! Props: id, icon name.
//! States: rest, hover (background fades in at `fast`), pressed, keyboard-focus ring; tab stop.
//! `send_button` is the filled round one of a message box (send, or stop while answering): 28 px,
//! dimmed and out of the tab order while it has nothing to send.
//! Entry points: `icon_btn`, `card_btn`, `send_button`.
use super::focus::FocusExt as _;
use super::hover_fade::{HoverFade, hover_fade};
use super::icon::icon;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, div, px};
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

/// The filled round button of a message box. Add `.on_click`.
pub fn send_button(
    id: impl Into<gpui::ElementId>,
    name: &str,
    label: &'static str,
    disabled: bool,
    cx: &App,
) -> Button {
    let t = theme(cx);
    let c = t.colors;
    let id: gpui::ElementId = id.into();
    let probe = crate::probes_enabled().then(|| id.to_string());
    Button::new(id)
        .accessibility_label(label)
        .disabled(disabled)
        .when_some(probe, |d, name| d.child(crate::probe(name)))
        .line_height(gpui::phi())
        .size(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(c.accent)
        .when(!disabled, |d| {
            d.cursor_pointer().relative().child(hover_fade(HoverFade {
                hover: c.accent_hover,
                pressed: None,
                radius: px(14.),
            }))
        })
        .ring_rounded(px(14.), cx)
        .child(div().relative().child(icon(name, 14., c.accent_fg)))
        .when(disabled, |d| d.opacity(0.4))
}
