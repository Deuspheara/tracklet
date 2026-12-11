//! The page of a new chat: one question, the message box in the middle of it, and a few ways to
//! begin.
//!
//! Owns: `render_agent_start`. Probes: `agent-starter-<n>`.
use super::super::*;
use crate::i18n;
use gpui::SharedString;

/// The width of the column.
const COLUMN: f32 = 720.;

/// What to begin with: the label, and what it puts in the box.
const STARTERS: [(i18n::Msg, i18n::Msg); 4] = [
    (
        i18n::MAC_AGENT_STARTER_NEXT,
        i18n::MAC_AGENT_STARTER_NEXT_PROMPT,
    ),
    (
        i18n::MAC_AGENT_STARTER_SUMMARISE,
        i18n::MAC_AGENT_STARTER_SUMMARISE_PROMPT,
    ),
    (
        i18n::MAC_AGENT_STARTER_FILE,
        i18n::MAC_AGENT_STARTER_FILE_PROMPT,
    ),
    (
        i18n::MAC_AGENT_STARTER_LINK,
        i18n::MAC_AGENT_STARTER_LINK_PROMPT,
    ),
];

impl Tracklet {
    pub(in crate::screens::agent) fn render_agent_start(
        &mut self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let mut column = div()
            .w_full()
            .max_w(px(COLUMN))
            .px(px(20.))
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(
                div()
                    .text_center()
                    .font_family(ui::FONT_DISPLAY)
                    .text_size(t.text.heading)
                    .line_height(px(28.))
                    .font_weight(FontWeight(600.))
                    .text_color(t.colors.text)
                    .child(i18n::t(i18n::MAC_AGENT_HEADING)),
            );
        column = match self.agent.unavailable().map(str::to_string) {
            Some(why) => column.child(
                div()
                    .text_center()
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::fill(i18n::t(i18n::MAC_AGENT_OFF), "why", why)),
            ),
            None => {
                let starters = STARTERS.iter().enumerate().map(|(i, (label, prompt))| {
                    button(
                        SharedString::from(format!("agent-starter-{i}")),
                        i18n::t(*label),
                        BtnKind::Secondary,
                        false,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.start_agent_message(i18n::t(*prompt), window, cx)
                    }))
                    .into_any_element()
                });
                let starters: Vec<AnyElement> = starters.collect();
                column.child(self.render_agent_composer(cx)).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(8.))
                        .children(starters),
                )
            }
        };
        // Without the box nothing else says why a request failed.
        if self.agent.unavailable().is_some()
            && let Some(e) = &self.agent.problem
        {
            column = column.child(
                div()
                    .text_center()
                    .text_color(t.colors.danger)
                    .child(e.clone()),
            );
        }
        // The box stands a little above the middle of the window.
        let above = (self.nav.win_h * 0.2).max(48.);
        div()
            .id("agent-start-page")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(
                div()
                    .w_full()
                    .pt(px(above))
                    .pb(px(48.))
                    .flex()
                    .justify_center()
                    .child(column),
            )
            .with_scrollbar()
            .into_any_element()
    }
}
