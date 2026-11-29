//! Segmented control container and segments, the foundation's `Tabs` and `Tab`: announced as a tab
//! list; one tab stop (the selected segment), Left / Right / Home / End move focus inside it, Enter
//! and Space choose.
//! Props: segment label, selected.
//! States: rest, hover (fill fades in), pressed, selected (one fill slides to the new segment at
//! `base`), keyboard-focus ring.
//! Entry points: `segmented_bar`, `segment`.
use super::focus::FocusExt as _;
use super::hover_fade::{HoverFade, hover_fade};
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, ElementId, FontWeight, SharedString, div, px};
use gpui_base::{Tab, Tabs};

/// Container of a segmented control; `id` tells it apart from its siblings.
pub fn segmented_bar(id: impl Into<ElementId>, cx: &App) -> Tabs {
    let t = theme(cx);
    Tabs::new(id)
        .h(px(metrics::CONTROL_H + 4.))
        .p(px(2.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .rounded_full()
        .bg(t.colors.control)
        .border_1()
        .border_color(t.colors.border_panel)
        .relative()
        .child(motion::slide_thumb(
            t.colors.control_active,
            px(metrics::CONTROL_H / 2.),
        ))
}

/// One segment of a [`segmented_bar`].
pub fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    cx: &App,
) -> Tab {
    let t = theme(cx);
    let c = t.colors;
    let label: SharedString = label.into();
    Tab::new(id)
        .selected(selected)
        .accessibility_label(label.clone())
        .line_height(gpui::phi())
        .h_full()
        .px(px(10.))
        .flex()
        .items_center()
        .rounded_full()
        .text_size(t.text.body)
        .font_weight(FontWeight(500.))
        .cursor_pointer()
        .border_1()
        .border_color(gpui::transparent_black())
        .text_color(if selected { c.text } else { c.text_tertiary })
        .relative()
        .when(selected, |d| d.child(motion::slide_target()))
        .when(!selected, |d| {
            d.hover(move |s| s.text_color(c.text_secondary))
                .child(hover_fade(HoverFade {
                    hover: c.row_hover,
                    pressed: None,
                    radius: px(metrics::CONTROL_H / 2.),
                }))
        })
        // The tab list decides which segment is the tab stop.
        .ring_rounded(px(metrics::CONTROL_H / 2.), cx)
        .child(div().relative().child(label))
}
