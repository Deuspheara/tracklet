//! Auth/onboarding screen bodies: tutorial.
//!
//! Owns: `render_*` step bodies on `AuthView`.
//! Entry points: `AuthView::render_<step>` (called from `auth/mod.rs`).
//! Depends on: `widgets`, `state`.
use super::state::*;
use super::widgets::*;
use gpui::{
    ClickEvent, Context, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div, img,
    prelude::*, px,
};
use ui::{icon, theme};

impl AuthView {
    /// Body column of the Welcome step.
    pub(crate) fn render_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let c = t.colors;
        let sw = f32::from(window.viewport_size().width);
        let _ = sw;
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(img(app_icon(102.)).size(px(102.)))
            .child(
                div()
                    .mt(px(36.))
                    .text_size(px(48.))
                    .line_height(px(56.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.text)
                    .child("Welcome to Tracklet"),
            )
            .child(
                div()
                    .mt(px(24.6))
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_size(px(13.))
                    .line_height(px(23.))
                    .text_color(c.text_tertiary)
                    .child("Tracklet is a local-first system for planning and building products.")
                    .child("Issues, projects and cycles stay fast, online or off."),
            )
            .child(
                action_button(
                    "get-started",
                    "Get started",
                    Look::Accent,
                    false,
                    337.,
                    48.,
                    cx,
                )
                .mt(px(31.4))
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
            )
    }
}

impl AuthView {
    /// Body column of the Command step.
    pub(crate) fn render_command(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let c = t.colors;
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(self.render_tutorial_title(
                "Meet the command menu",
                "Complete any action in seconds by typing it into the command menu.",
                cx,
            ))
            .child(
                div()
                    .mt(px(32.))
                    .w(px(600.))
                    .h(px(190.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c.border_subtle)
                    .child(
                        div()
                            .mt(px(24.))
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(c.text)
                            .child("Try opening the command menu with:"),
                    )
                    .child(
                        div()
                            .mt(px(32.))
                            .flex()
                            .gap(px(12.))
                            .child(keycap("\u{2318}", 80., 36., cx))
                            .child(keycap("K", 80., 36., cx)),
                    ),
            )
            .child(self.render_continue_link("command-continue", cx))
    }
}

impl AuthView {
    /// Body column of the Shortcuts step.
    pub(crate) fn render_shortcuts(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let c = t.colors;
        let row = |keys: &[&str], what: &str| {
            div()
                .h(px(40.))
                .w_full()
                .px(px(20.))
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(c.border_subtle)
                .text_size(t.text.body)
                .text_color(c.text_secondary)
                .child(what.to_string())
                .child(
                    div().flex().gap(px(6.)).children(
                        keys.iter()
                            .map(|k| ui::kbd(k.to_string(), cx).into_any_element()),
                    ),
                )
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(self.render_tutorial_title(
                "Move at the speed of thought",
                "Everything has a shortcut. These three get you most of the way.",
                cx,
            ))
            .child(
                div()
                    .mt(px(32.))
                    .w(px(480.))
                    .flex()
                    .flex_col()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c.border_subtle)
                    .overflow_hidden()
                    .child(row(&["C"], "Create an issue"))
                    .child(row(&["G", "I"], "Go to your inbox"))
                    .child(row(&["?"], "Show all shortcuts")),
            )
            .child(self.render_continue_link("shortcuts-continue", cx))
    }
}

impl AuthView {
    /// Body column of the Ready step.
    pub(crate) fn render_ready(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let c = t.colors;
        let busy = self.busy;
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .size(px(56.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(c.accent_soft)
                    .child(icon("check", 24., c.accent)),
            )
            .child(
                div()
                    .mt(px(24.))
                    .text_size(px(24.))
                    .line_height(px(32.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.text)
                    .child("You\u{2019}re all set"),
            )
            .child(
                div()
                    .mt(px(10.))
                    .text_size(px(14.))
                    .text_color(c.text_tertiary)
                    .child("Your workspace is ready. Everything is saved on this device first."),
            )
            .child(
                action_button(
                    "open-app",
                    "Open Tracklet",
                    Look::Accent,
                    busy,
                    240.,
                    40.,
                    cx,
                )
                .mt(px(32.))
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx))),
            )
    }
}
