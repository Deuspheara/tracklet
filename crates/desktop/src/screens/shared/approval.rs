//! One thing an agent waits to do: what exactly, why a person is asked, yes or no. The agent
//! screen shows it inside the chat, the agent actions page in its list.
//!
//! Owns: `ApprovalLook`, `Tracklet::render_approval`. The buttons are `agent-approve-<n>`,
//! `agent-batch-<n>` and `agent-reject-<n>`.
//! Depends on: `services::api_ai`, `agent_words`.
//! Not allowed: deciding anything itself: the caller sends the verdict.
use super::*;
use crate::i18n;
use crate::services::api_ai::Approval;
use gpui::{Div, SharedString};

/// How one card is drawn.
#[derive(Clone, Copy)]
pub(crate) struct ApprovalLook {
    /// Tells the cards on screen apart.
    pub index: usize,
    /// The most rows the workspace lets one batch cover.
    pub most: i64,
    /// A verdict is on its way: the buttons wait.
    pub busy: bool,
}

impl Tracklet {
    /// The card's contents; the caller gives it its frame.
    pub(crate) fn render_approval(
        &self,
        approval: &Approval,
        look: ApprovalLook,
        cx: &mut Context<Self>,
        decide: impl Fn(&mut Self, bool, Option<i64>, &mut Context<Self>) + Clone + 'static,
    ) -> Div {
        let t = theme(cx);
        let ApprovalLook { index, most, busy } = look;
        let mut why = agent_words::reason(approval, display_now_ms());
        if approval.requested_for != self.me
            && let Some(name) = &approval.requested_name
        {
            why.push_str(" \u{b7} ");
            why.push_str(&i18n::fill(
                i18n::t(i18n::MAC_AGENT_REQUESTED_FOR),
                "name",
                name,
            ));
        }
        let mut buttons = div().mt(px(8.)).flex().flex_wrap().gap(px(8.));
        // Nobody approves what they cannot read; refusing it is allowed.
        if !approval.hidden {
            let decide = decide.clone();
            let yes = button(
                SharedString::from(format!("agent-approve-{index}")),
                i18n::t(i18n::MAC_AGENT_APPROVE),
                BtnKind::Primary,
                busy,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| decide(this, true, None, cx)));
            buttons = buttons.child(yes);
        }
        if let Some(rows) = agent_words::batch_offer(approval, most) {
            let decide = decide.clone();
            let more = button(
                SharedString::from(format!("agent-batch-{index}")),
                i18n::fill(i18n::t(i18n::MAC_AGENT_APPROVE_BATCH), "count", rows),
                BtnKind::Secondary,
                busy,
                cx,
            )
            .tooltip_with_shortcut(
                i18n::fill(i18n::t(i18n::MAC_AGENT_APPROVE_BATCH_HINT), "count", rows),
                None,
            )
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| decide(this, true, Some(rows), cx)),
            );
            buttons = buttons.child(more);
        }
        let no = button(
            SharedString::from(format!("agent-reject-{index}")),
            i18n::t(i18n::MAC_AGENT_REJECT),
            BtnKind::Ghost,
            busy,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| decide(this, false, None, cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .min_w_0()
                    .text_size(t.text.body)
                    .line_height(px(20.))
                    .text_color(t.colors.text)
                    .child(approval.summary.clone()),
            )
            .child(
                div()
                    .text_size(t.text.small)
                    .line_height(px(18.))
                    .text_color(t.colors.text_meta)
                    .child(why),
            )
            .child(buttons.child(no))
    }
}
