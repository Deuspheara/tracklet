//! Centered dialog card (title row, body, footer); caller adds the scrim and the focus trap.
//! Assistive technology reads it as a dialog named by its title, or, for a question that waits for
//! an answer, as an alert dialog that also reads the question (`alert_card`).
//! Props: width, title (and its drawing when it is more than words), close slot.
//! States: rest only (scrim is the caller's).
//! Entry points: `dialog_card`, `alert_card`, `dialog_card_titled`, `dialog_semantics`.
use crate::theme::*;
use gpui::prelude::*;
use gpui::{AnyElement, App, Div, ElementId, FontWeight, Role, SharedString, Stateful, div, px};
use gpui_base::{ObservedElement, TestSupportExt as _};

/// An element as the accessibility tests observe it (the element itself in the app).
pub type Observed<E> = ObservedElement<E>;

/// Make `el` the dialog called `name`: what a screen reader announces when focus enters it.
pub fn dialog_semantics(
    el: Div,
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
) -> Observed<Stateful<Div>> {
    el.id(id)
        .role(Role::Dialog)
        .aria_label(name.into())
        .test_support()
}

/// Centered dialog card (title row with close affordance slot, body, footer). The caller adds the
/// scrim.
pub fn dialog_card(
    w: f32,
    title: impl Into<SharedString>,
    close: AnyElement,
    cx: &App,
) -> Observed<Stateful<Div>> {
    let title: SharedString = title.into();
    dialog_card_titled(w, title.clone(), title, close, cx)
}

/// [`dialog_card`] whose title row shows `heading` (a mark and words), named `name`.
pub fn dialog_card_titled(
    w: f32,
    name: impl Into<SharedString>,
    heading: impl IntoElement,
    close: AnyElement,
    cx: &App,
) -> Observed<Stateful<Div>> {
    card(w, heading, close, cx)
        .role(Role::Dialog)
        .aria_label(name.into())
        .test_support()
}

/// A [`dialog_card`] that asks before doing: `question` is read with the title.
pub fn alert_card(
    w: f32,
    title: impl Into<SharedString>,
    question: impl Into<SharedString>,
    close: AnyElement,
    cx: &App,
) -> Observed<Stateful<Div>> {
    let title: SharedString = title.into();
    card(w, title.clone(), close, cx)
        .role(Role::AlertDialog)
        .aria_label(title)
        .aria_description(question.into())
        .test_support()
}

fn card(w: f32, heading: impl IntoElement, close: AnyElement, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    div()
        .id("dialog")
        .w(px(w))
        .flex()
        .flex_col()
        .rounded(t.radii.xl)
        .bg(c.popover)
        .border_1()
        .border_color(c.border_strong)
        .shadow_lg()
        .child(
            div()
                .h(px(44.))
                .px(px(20.))
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(c.border_subtle)
                .text_size(t.text.body)
                .font_weight(FontWeight(500.))
                .text_color(c.text)
                .child(heading)
                .child(close),
        )
}
