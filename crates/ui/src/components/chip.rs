//! Pills and chips: small chip, 24 px row pill, label pill, large chip, property chip.
//! Props: label, colour dot, lead glyph, max width.
//! States: rest only (caller adds hover/click).
//! Entry points: `chip`, `pill`, `label_pill`, `labels_pill`, `chip_lg`, `prop_chip`.
use crate::i18n;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{AnyElement, App, Div, FontWeight, Hsla, SharedString, div, px};

/// Small bordered chip: colour dot + label (18 px high).
pub fn chip(label: impl Into<SharedString>, color: Hsla, cx: &gpui::App) -> impl IntoElement {
    let t = theme(cx);
    div()
        .h(px(18.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded_full()
        .border_1()
        .border_color(t.colors.border)
        .text_size(t.text.micro)
        .text_color(t.colors.muted)
        .child(div().size(px(6.)).rounded_full().bg(color))
        .child(label.into())
}

/// Row chip (label / project / due / sub-issue progress): 24 high pill, 1px hairline, 12px meta text.
/// `lead` is the leading glyph (colour dot, icon or progress ring); text truncates at `max_w`.
pub fn pill(
    lead: Option<AnyElement>,
    label: impl Into<SharedString>,
    max_w: f32,
    cx: &gpui::App,
) -> gpui::Div {
    let t = theme(cx);
    div()
        .h(px(24.))
        .min_w_0()
        .overflow_hidden()
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .border_1()
        .border_color(t.colors.border_panel)
        .text_size(t.text.small)
        .text_color(t.colors.text_meta)
        .children(lead.map(|l| div().flex_none().child(l)))
        .child(
            div()
                .min_w_0()
                .max_w(px(max_w))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label.into()),
        )
}

/// Label pill: 8px colour dot + name.
pub fn label_pill(label: impl Into<SharedString>, color: Hsla, cx: &gpui::App) -> gpui::Div {
    pill(
        Some(
            div()
                .size(px(8.))
                .flex_none()
                .rounded_full()
                .bg(color)
                .into_any_element(),
        ),
        label,
        110.,
        cx,
    )
}

/// Several labels as one pill: up to three colour dots and the count, so a crowded row does not
/// squeeze each name down to nothing.
pub fn labels_pill(colors: &[Hsla], cx: &gpui::App) -> gpui::Div {
    let dots = div()
        .flex()
        .gap(px(2.))
        .children(
            colors
                .iter()
                .take(3)
                .map(|c| div().size(px(8.)).flex_none().rounded_full().bg(*c)),
        )
        .into_any_element();
    pill(
        Some(dots),
        i18n::fill(i18n::t(i18n::MAC_UI_N_LABELS), "count", colors.len()),
        64.,
        cx,
    )
    .flex_none()
}

/// 24 px pill with a colour dot and a label (rail labels, sub-issue labels). The text truncates at `max_text`.
pub fn chip_lg(
    label: impl Into<SharedString>,
    color: Hsla,
    max_text: Option<f32>,
    cx: &App,
) -> Div {
    let t = theme(cx);
    let text = div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .when_some(max_text, |d, w| d.max_w(px(w)))
        .child(label.into());
    div()
        .h(px(24.))
        .px(px(8.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .border_1()
        .border_color(t.colors.border_subtle)
        .text_size(t.text.small)
        .font_weight(FontWeight(500.))
        .text_color(t.colors.text_secondary)
        .child(div().size(px(8.)).flex_none().rounded_full().bg(color))
        .child(text)
}

/// Property chip in the create modal footer row: icon, optional label, 24 high.
pub fn prop_chip(lead: AnyElement, label: Option<SharedString>, set: bool, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .border_1()
        .border_color(t.colors.border_panel)
        .bg(t.colors.popover_field)
        .text_size(t.text.small)
        .font_weight(gpui::FontWeight(500.))
        .text_color(if set {
            t.colors.text
        } else {
            t.colors.text_tertiary
        })
        .child(lead)
        .children(label)
}
