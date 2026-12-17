//! The root stage machine and its render: cached-snapshot first paint, connecting, login, ready.
//!
//! Owns: `Stage` and `impl Render for Root`. Not allowed: network calls (see `session`).
use super::Root;
use crate::app::Tracklet;
use crate::i18n;
use gpui::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, Styled, Window, div, px,
};
use ui::{metrics, theme};

/// Where the window is in its life: sign-in, connecting, or running.
pub(super) enum Stage {
    /// Sign-in and first-run onboarding screens (`AuthView`).
    Login,
    Connecting,
    Ready(Entity<Tracklet>),
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The running app draws its own title bar; the screens before it get a bare one, so the
        // window can still be moved.
        if matches!(self.stage, Stage::Ready(_)) {
            return self.render_stage(window, cx);
        }
        crate::screens::shared::presence::forget_all();
        div()
            .size_full()
            .relative()
            .child(self.render_stage(window, cx))
            .child(
                ui::window_drag_area(div().id("title-bar"))
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(metrics::TITLE_BAR_H))
                    .children(ui::stand_in_lights(cx)),
            )
            .into_any_element()
    }
}

impl Root {
    fn render_stage(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        match &self.stage {
            Stage::Ready(app) => div().size_full().child(app.clone()).into_any_element(),
            Stage::Connecting => {
                if let Some(s) = &self.snapshot {
                    // First paint from the cached snapshot: read-only rows while the pool hydrates.
                    if !s.rows.is_empty() && !self.painted_once.replace(true) {
                        eprintln!(
                            "first paint (cached snapshot): {:.0} ms after process start",
                            self.started.elapsed().as_secs_f64() * 1000.0
                        );
                    }
                    let rows: Vec<AnyElement> = s
                        .rows
                        .iter()
                        .map(|(ident, title, kind, _c, p)| {
                            div()
                                .h(px(32.))
                                .px(px(16.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .border_b_1()
                                .border_color(t.colors.border.opacity(0.5))
                                .child(div().w(px(14.)).child(ui::priority_icon(*p, cx)))
                                .child(
                                    div()
                                        .w(px(58.))
                                        .text_size(t.text.small)
                                        .text_color(t.colors.faint)
                                        .child(ident.clone()),
                                )
                                .child(ui::status_icon(*kind, t.colors.muted, 14.))
                                .child(div().flex_1().child(title.clone()))
                                .into_any_element()
                        })
                        .collect();
                    div()
                        .size_full()
                        .bg(t.colors.bg)
                        .text_color(t.colors.text)
                        .flex()
                        .flex_col()
                        .pt(px(metrics::TITLE_BAR_H))
                        .child(
                            div()
                                .h(px(44.))
                                .px(px(16.))
                                .flex()
                                .items_center()
                                .border_b_1()
                                .border_color(t.colors.border)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(s.title.clone()),
                        )
                        .children(rows)
                        .into_any_element()
                } else {
                    // No local data yet: the shape of the list that is on its way.
                    div()
                        .size_full()
                        .bg(t.colors.bg)
                        .text_color(t.colors.muted)
                        .flex()
                        .flex_col()
                        .pt(px(metrics::TITLE_BAR_H))
                        .child(
                            div()
                                .h(px(44.))
                                .px(px(16.))
                                .flex()
                                .items_center()
                                .border_b_1()
                                .border_color(t.colors.border)
                                .text_size(t.text.small)
                                .child(i18n::t(i18n::MAC_MENU_CONNECTING)),
                        )
                        .child(ui::skeleton_rows(10, cx))
                        .into_any_element()
                }
            }
            Stage::Login => {
                let _ = window;
                div()
                    .size_full()
                    .child(self.auth.clone())
                    .into_any_element()
            }
        }
    }
}
