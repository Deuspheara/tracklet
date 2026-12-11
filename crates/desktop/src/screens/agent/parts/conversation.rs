//! The open chat: its turns in a reading column that follows what is written unless the person
//! scrolled up, the way back to the end, and the message box under it.
//!
//! Owns: `render_agent_conversation`, `Counters`. Probes: `agent-latest`.
use super::super::*;
use crate::i18n;

/// The width of the reading column.
pub(super) const COLUMN: f32 = 720.;

/// What numbers the controls of a conversation, oldest first: turns are only ever added at the
/// end, so a control keeps its number.
#[derive(Default)]
pub(super) struct Counters {
    pub turns: usize,
    pub steps: usize,
    pub approvals: usize,
    pub undos: usize,
    pub cards: usize,
}

impl Counters {
    /// The next number of the count `of`.
    pub fn next(of: &mut usize) -> usize {
        *of += 1;
        *of - 1
    }
}

impl Tracklet {
    pub(in crate::screens::agent) fn render_agent_conversation(
        &mut self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let mut column = div()
            .w_full()
            .max_w(px(COLUMN))
            .px(px(20.))
            .pt(px(24.))
            .pb(px(32.))
            .flex()
            .flex_col()
            .gap(px(32.));
        let chat = self.agent.chat_shown().cloned();
        if let Some(e) = &self.agent.chat.error {
            column = column.child(
                div()
                    .text_center()
                    .text_color(t.colors.danger)
                    .child(i18n::fill(i18n::t(i18n::MAC_AGENT_CHAT_FAILED), "error", e)),
            );
        }
        match &chat {
            Some(chat) => {
                let mut counters = Counters::default();
                for turn in &chat.turns {
                    column =
                        column.child(self.render_agent_turn(turn, chat.batch, &mut counters, cx));
                }
            }
            None if self.agent.chat.error.is_none() => {
                let radius = t.radii.md;
                column = column
                    .child(div().flex().justify_end().child(ui::skeleton(
                        0,
                        Some(280.),
                        40.,
                        radius,
                        cx,
                    )))
                    .child(ui::skeleton(1, None, 16., radius, cx))
                    .child(ui::skeleton(2, Some(420.), 16., radius, cx));
            }
            None => {}
        }
        let scroll = div()
            .id("agent-conversation")
            .size_full()
            .overflow_y_scroll()
            .child(div().w_full().flex().justify_center().child(column))
            .with_scrollbar_for(&self.agent.scroll);
        let latest = (chat.is_some() && !self.agent_at_end()).then(|| {
            let button = ui::bar_button("agent-latest", "arrow-down", false, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_AGENT_LATEST), None)
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe("agent-latest".to_string()))
                })
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.agent_to_latest(cx)));
            div()
                .absolute()
                .bottom(px(8.))
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .child(button)
        });
        let composer = self.render_agent_composer(cx);
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(scroll)
                    .children(latest),
            )
            .child(
                div().w_full().flex_none().flex().justify_center().child(
                    div()
                        .w_full()
                        .max_w(px(COLUMN))
                        .px(px(20.))
                        .pb(px(12.))
                        .child(composer),
                ),
            )
            .into_any_element()
    }
}
