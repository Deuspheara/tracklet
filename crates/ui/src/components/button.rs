//! 28 px pill button with kinds (primary, secondary, ghost, danger); focus ring, disabled.
//! Built on the foundation's `Button`: Enter and Space activate, a disabled button takes no click,
//! leaves the tab order and is announced as disabled; the label is its accessible name.
//! Props: kind (`BtnKind`), label, disabled, focus.
//! States: rest, hover (fill fades in at `fast`), pressed (fill + dim, gpui has no element scale),
//! keyboard-focus ring (1px accent, 2px away, keyboard only), disabled; tab stop.
//! Entry points: `button`.
use super::focus::FocusExt as _;
use super::hover_fade::{HoverFade, hover_fade, pressed_fill};
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, ElementId, FontWeight, SharedString, px};
use gpui_base::Button;

/// Visual weight of a button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BtnKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// 28 px button. Keyboard focus draws a ring around it (`FocusExt`).
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: BtnKind,
    disabled: bool,
    cx: &App,
) -> Button {
    let t = theme(cx);
    let c = t.colors;
    let (bg, hover, pressed, fg, border) = match kind {
        BtnKind::Primary => (
            c.accent,
            c.accent_hover,
            c.accent.opacity(0.85),
            c.accent_fg,
            gpui::transparent_black(),
        ),
        // Tints, so that it stands out from a page and from a dialog alike.
        BtnKind::Secondary => (
            c.row_hover,
            c.row_hover,
            pressed_fill(c.row_hover, false),
            c.text,
            c.border_strong,
        ),
        BtnKind::Ghost => (
            gpui::transparent_black(),
            c.row_hover,
            c.control_active,
            c.text_secondary,
            gpui::transparent_black(),
        ),
        BtnKind::Danger => (
            c.danger,
            c.danger.opacity(0.88),
            c.danger.opacity(0.78),
            c.accent_fg,
            gpui::transparent_black(),
        ),
    };
    let radius = px(metrics::CONTROL_H / 2.);
    let id: ElementId = id.into();
    let name = crate::probes_enabled().then(|| id.to_string());
    let label: SharedString = label.into();
    Button::new(id)
        .accessibility_label(label.clone())
        .disabled(disabled)
        .when_some(name, |d, name| d.child(crate::probe(name)))
        .h(px(metrics::CONTROL_H))
        .px(px(12.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(radius)
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(t.text.small)
        .font_weight(FontWeight(500.))
        .text_color(fg)
        .whitespace_nowrap()
        .when(!disabled, |d| {
            d.relative().child(hover_fade(HoverFade {
                hover,
                pressed: Some(pressed),
                radius,
            }))
        })
        // The foundation sets a tight line height; keep the text where it was.
        .line_height(gpui::phi())
        .child(label)
        .ring_rounded(radius, cx)
        .when(disabled, |d| d.opacity(0.4))
        .when(!disabled, |d| {
            d.cursor_pointer().active(motion::pressed_scale)
        })
}
