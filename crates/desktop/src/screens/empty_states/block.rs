//! The shared empty-state block (illustration, title, body, actions) and its buttons.
//!
//! Owns: `cta`, `secondary`, `empty_block`, `column_empty`, offline / error blocks.
//! Entry points: `empty_block` (used by every list-like screen).
//! Depends on: `illustrations::Art`, `ui::button`.
use super::*;
use crate::i18n;
use gpui::SharedString;
use ui::{BtnKind, button};

/// Accent call-to-action (28 high) with an optional trailing keycap (`Create issue [C]`).
pub(crate) fn cta(
    id: &'static str,
    label: &'static str,
    key: Option<&'static str>,
    cx: &App,
) -> ui::Button {
    let t = theme(cx);
    button(id, label, BtnKind::Primary, false, cx).when_some(key, |d, k| {
        d.child(
            div()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(t.radii.sm)
                .border_1()
                .border_color(t.colors.accent_fg.opacity(0.3))
                .bg(t.colors.accent_fg.opacity(0.2))
                .text_size(t.text.micro)
                .child(k),
        )
    })
}

/// Neutral secondary action.
pub(crate) fn secondary(id: &'static str, label: &'static str, cx: &App) -> ui::Button {
    button(id, label, BtnKind::Secondary, false, cx)
}

/// The shared empty-state block, vertically centred at ~45 % of the content height. `page` uses the
/// larger 15 px title of page-level empties.
pub(crate) fn empty_block(
    art: Art,
    title: impl Into<SharedString>,
    body: Option<SharedString>,
    actions: Vec<AnyElement>,
    page: bool,
    cx: &App,
) -> AnyElement {
    let t = theme(cx);
    div()
        .id("empty-state")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px(px(40.))
        // Centre of the block sits at 45 % of the pane (the pane centre is 50 %).
        .pb(px(56.))
        .child(icon(art.asset(), 64., t.colors.text_quaternary))
        .child(
            div()
                .mt(px(16.))
                .text_size(if page { px(15.) } else { t.text.body })
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text)
                .child(title.into()),
        )
        .when_some(body, |d, b| {
            d.child(
                div()
                    .mt(px(6.))
                    .max_w(px(360.))
                    .text_size(t.text.body)
                    .line_height(px(20.))
                    .text_center()
                    .text_color(t.colors.text_tertiary)
                    .child(b),
            )
        })
        .when(!actions.is_empty(), |d| {
            d.child(
                div()
                    .mt(px(20.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .children(actions),
            )
        })
        .into_any_element()
}

/// Empty board column: a quiet label at rest, a dashed drop zone while a card is dragged.
pub(crate) fn column_empty(dragging: bool, cx: &App) -> AnyElement {
    let t = theme(cx);
    div()
        .h(px(if dragging { 80. } else { 40. }))
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radii.lg)
        .text_size(t.text.small)
        .when(dragging, |d| {
            d.border_1()
                .border_dashed()
                .border_color(t.colors.border_strong)
                .text_color(t.colors.text_tertiary)
        })
        .when(!dragging, |d| d.text_color(t.colors.text_quaternary))
        .child(i18n::t(i18n::MAC_EMPTY_NO_ISSUES))
        .into_any_element()
}

impl Tracklet {
    /// Offline cold start / error blocks, available to any screen that cannot load.
    #[allow(dead_code)]
    pub(crate) fn render_offline_block(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let retry = secondary("empty-retry", i18n::t(i18n::MAC_EMPTY_RETRY), cx).into_any_element();
        empty_block(
            Art::CloudOff,
            i18n::t(i18n::MAC_EMPTY_YOU_ARE_OFFLINE),
            Some(i18n::t(i18n::MAC_EMPTY_DEVICE_DATA).into()),
            vec![retry],
            true,
            cx,
        )
    }

    #[allow(dead_code)]
    /// Generic error block with retry / copy-details actions.
    pub(crate) fn render_error_block(
        &mut self,
        summary: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let again =
            secondary("empty-try-again", i18n::t(i18n::MAC_EMPTY_TRY_AGAIN), cx).into_any_element();
        let copy = secondary(
            "empty-copy-details",
            i18n::t(i18n::MAC_EMPTY_COPY_DETAILS),
            cx,
        )
        .into_any_element();
        empty_block(
            Art::Alert,
            i18n::t(i18n::MAC_EMPTY_SOMETHING_WENT_WRONG),
            Some(summary.to_string().into()),
            vec![again, copy],
            true,
            cx,
        )
    }
}
