//! Onboarding page wrapping the real palette panel ("Meet the command menu").
//!
//! Owns: `Tracklet::render_onboarding_page`.
//! Entry points: `onboarding_page`.
//! Depends on: `palette`.
use super::*;
use crate::i18n;
use gpui::relative;

impl Tracklet {
    /// Onboarding step "Meet the command menu": plain canvas, caption, the real palette panel,
    /// Continue button and pagination dots (no scrim).
    pub(crate) fn render_onboarding_page(
        &self,
        panel: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        deferred(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(t.colors.canvas)
                .occlude()
                .child(
                    div()
                        .absolute()
                        .top(px(156.))
                        .w_full()
                        .flex()
                        .justify_center()
                        .text_size(t.text.body)
                        .text_color(t.colors.text_secondary)
                        .child(i18n::t(i18n::MAC_SHELL_LET_STRY_IT_OUT_FILTER)),
                )
                .child(
                    div()
                        .absolute()
                        .top(relative(0.268))
                        .left(relative(0.5))
                        .ml(px(-metrics::PALETTE_W / 2.))
                        .w(px(metrics::PALETTE_W))
                        .rounded(t.radii.xl)
                        .bg(t.colors.popover)
                        .border_1()
                        .border_color(t.colors.border_subtle)
                        .shadow_lg()
                        .overflow_hidden()
                        .child(panel),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(550.))
                        .left(relative(0.5))
                        .ml(px(-168.))
                        .w(px(336.))
                        .h(px(48.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(t.radii.lg)
                        .bg(t.colors.accent.opacity(0.9))
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.accent_fg)
                        .child(i18n::t(i18n::MAC_SHELL_CONTINUE)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(726.))
                        .w_full()
                        .flex()
                        .justify_center()
                        .gap(px(22.))
                        .children((0..7).map(|i| {
                            div().size(px(6.)).rounded_full().bg(if i == 2 {
                                t.colors.text_tertiary
                            } else {
                                t.colors.border_strong
                            })
                        })),
                ),
        )
        .with_priority(10)
        .into_any_element()
    }
}
