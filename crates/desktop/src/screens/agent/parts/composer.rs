//! The one box the agent is asked from: what to say, and the button that sends it or stops the
//! answer. Enter sends, Shift-Enter breaks the line; the box grows with what is written.
//!
//! Owns: `render_agent_composer`. Probes: `agent-prompt`, `agent-send`, `agent-stop`.
//! Depends on: `shared::agent_words`.
use super::super::*;
use crate::i18n;

/// The tallest the box grows before it scrolls.
const TALLEST: f32 = 200.;

const ACTS: i18n::Msg = i18n::MAC_AGENT_RIGHTS;

impl Tracklet {
    pub(super) fn render_agent_composer(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let placeholder = match self.agent.shown {
            Some(_) => i18n::t(i18n::MAC_AGENT_REPLY),
            None => i18n::t(i18n::MAC_AGENT_ASK),
        };
        let field = self.agent.prompt.clone();
        field.update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        let target = field.clone();
        let area = div()
            .id("agent-prompt")
            .silent()
            .max_h(px(TALLEST))
            .min_h(px(36.))
            .w_full()
            .px(px(8.))
            .pt(px(4.))
            .overflow_y_scroll()
            .cursor_text()
            .text_size(px(14.))
            .line_height(px(21.))
            .text_color(t.colors.text)
            .on_click(move |_, window, cx| target.update(cx, |i, cx| i.focus(window, cx)))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("agent-prompt".to_string()))
            })
            .child(field)
            .with_scrollbar_for(&self.agent.prompt_scroll);
        let button = match self.agent.going() {
            // While it answers nothing can be sent, and it can be stopped.
            Some(run) => ui::send_button(
                "agent-stop",
                "stop",
                i18n::t(i18n::MAC_AGENT_STOP),
                self.agent.pending.contains(&run),
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.stop_agent(run, cx))),
            None => ui::send_button(
                "agent-send",
                "arrow-up",
                i18n::t(i18n::MAC_AGENT_SEND),
                !self.agent_can_send(cx),
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.send_agent_message(cx))),
        };
        let card = div()
            .w_full()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(t.radii.xl)
            .border_1()
            .border_color(if self.agent.focused {
                t.colors.border_focus
            } else {
                t.colors.border_strong
            })
            .bg(t.colors.raised)
            .shadow_sm()
            .child(area)
            .child(div().flex().justify_end().child(button));
        let limits = self.agent.chats.items.first().map(|l| l.limits.as_slice());
        let bounds = agent_words::bounds(limits.unwrap_or_default());
        // An open chat can be read while the agent is off: say why nothing can be sent.
        let off = self
            .agent
            .unavailable()
            .filter(|_| self.agent.shown.is_some())
            .map(|why| i18n::fill(i18n::t(i18n::MAC_AGENT_OFF), "why", why));
        let problem = self.agent.problem.clone().or(off).map(|e| {
            div()
                .id("agent-problem")
                .role(gpui::Role::Alert)
                .aria_label(e.clone())
                .mb(px(8.))
                .text_center()
                .text_size(t.text.body)
                .text_color(t.colors.danger)
                .child(agent_words::sentence(&e))
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .children(problem)
            .child(card)
            .child(
                div()
                    .mt(px(8.))
                    .text_center()
                    .text_size(t.text.small)
                    .line_height(px(17.))
                    .text_color(t.colors.text_tertiary)
                    .child(format!("{} {bounds}", i18n::t(ACTS)).trim().to_string()),
            )
            .into_any_element()
    }
}
