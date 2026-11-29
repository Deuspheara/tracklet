//! 28 px round header tab whose active fill slides between tabs.
//! Props: label, active.
//! States: rest (filled, hairline), hover (lighter fill fades in), pressed, active (the row's sliding fill travels
//! to it at `base`).
//! Entry points: `tab_row` (the row holding the tabs, with the sliding fill), `tab_button` (a
//! pill that is a tab: the foundation's `Tab`, keyboard focus ring, `.on_click`), `tab_pill` (the
//! drawing alone).
use super::focus::FocusExt as _;
use super::hover_fade::HoverBgExt as _;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{App, Div, ElementId, FontWeight, SharedString, div, px};
use gpui_base::Tab;

/// Height of a tab, and of every other control of a view bar.
const PILL_H: f32 = metrics::CONTROL_H;

/// The row of a group of tabs: add `tab_button`s to it.
pub fn tab_row(cx: &App) -> Div {
    let c = theme(cx).colors;
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .child(motion::slide_thumb(c.control_active, px(PILL_H / 2.)))
}

/// A header tab pill. Add the id and `on_click` on a wrapper.
pub fn tab_pill(label: impl Into<SharedString>, active: bool, cx: &App) -> Div {
    let t = theme(cx);
    let c = t.colors;
    let label: SharedString = label.into();
    div()
        .relative()
        .when(crate::probes_enabled(), |d| {
            d.child(crate::probe(format!("tab-{}", label.to_lowercase())))
        })
        .h(px(PILL_H))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded_full()
        .border_1()
        .border_color(c.border_panel)
        .text_size(t.text.small)
        .font_weight(FontWeight(500.))
        .text_color(if active { c.text } else { c.text_tertiary })
        .map(|d| {
            if active {
                d.child(motion::slide_target())
            } else {
                // The resting fill is the pill's own; the sliding one stands for the tab showing.
                d.bg(c.control)
                    .hover(move |s| s.text_color(c.text))
                    .hover_bg(c.control_hover, px(PILL_H / 2.))
            }
        })
        .child(div().relative().child(label))
}

/// A header tab: a [`tab_pill`] that assistive technology and the keyboard see as a tab.
pub fn tab_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Tab {
    let label: SharedString = label.into();
    let radius = px(PILL_H / 2.);
    Tab::new(id)
        .selected(active)
        .accessibility_label(label.clone())
        .line_height(gpui::phi())
        .flex_none()
        .cursor_pointer()
        .rounded(radius)
        .border_1()
        .border_color(gpui::transparent_black())
        .m(px(-1.))
        .tab_stop_ring_rounded(radius, cx)
        .child(tab_pill(label, active, cx))
}
