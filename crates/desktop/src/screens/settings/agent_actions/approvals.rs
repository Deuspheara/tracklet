//! What waits for a person's decision, and what agents changed, with its undo.
//!
//! Owns: `render_agent_{approvals,changes}`.
//! Entry points: called by `render_agent_actions_page`.
//! Depends on: `services::api_ai`, `words`.
use super::super::*;
use super::{meta, nothing, prose, since, trouble, words};
use crate::services::api_ai::{AgentOverview, Approval, Call};
use gpui::Div;

impl Tracklet {
    pub(super) fn render_agent_approvals(
        &self,
        page: &AgentOverview,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows: Vec<AnyElement> = page
            .approvals
            .iter()
            .enumerate()
            .map(|(i, a)| self.render_agent_approval(i, a, page.rules.batch, cx))
            .collect();
        div()
            .child(section_head("Waiting for approval", None, cx))
            .child(if rows.is_empty() {
                nothing("Nothing is waiting", cx)
            } else {
                card(rows, cx)
            })
    }

    fn render_agent_approval(
        &self,
        i: usize,
        a: &Approval,
        most: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = a.id;
        let busy = self.settings.agents.pending.contains(&id);
        let mut why = words::reason(a, display_now_ms());
        if a.requested_for != self.me
            && let Some(name) = &a.requested_name
        {
            why.push_str(&format!(" \u{b7} for {name}"));
        }
        let decide =
            move |this: &mut Self, approve: bool, batch: Option<i64>, cx: &mut Context<Self>| {
                this.decide_approval(id, approve, batch, cx)
            };
        let mut buttons = div().mt(px(8.)).flex().flex_wrap().gap(px(8.));
        // Nobody approves what they cannot read; refusing it is allowed.
        if !a.hidden {
            let yes = button(
                SharedString::from(format!("agent-approve-{i}")),
                "Approve",
                BtnKind::Primary,
                busy,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| decide(this, true, None, cx)));
            buttons = buttons.child(yes);
        }
        if let Some(rows) = words::batch_offer(a, most) {
            let more = button(
                SharedString::from(format!("agent-batch-{i}")),
                format!("Approve, and up to {rows} more like it"),
                BtnKind::Secondary,
                busy,
                cx,
            )
            .tooltip_with_shortcut(
                format!("Also allow up to {rows} more rows of this kind in this run, for an hour"),
                None,
            )
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| decide(this, true, Some(rows), cx)),
            );
            buttons = buttons.child(more);
        }
        let no = button(
            SharedString::from(format!("agent-reject-{i}")),
            "Reject",
            BtnKind::Ghost,
            busy,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| decide(this, false, None, cx)));
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(prose(a.summary.clone(), cx))
            .child(meta(why, cx))
            .child(buttons.child(no))
            .into_any_element()
    }

    pub(super) fn render_agent_changes(&self, page: &AgentOverview, cx: &mut Context<Self>) -> Div {
        let rows: Vec<AnyElement> = page
            .calls
            .iter()
            .enumerate()
            .map(|(i, c)| self.render_agent_call(i, c, cx))
            .collect();
        div()
            .child(section_head(
                "Changes",
                Some("Made through agents, newest first."),
                cx,
            ))
            .child(if rows.is_empty() {
                nothing("Nothing yet", cx)
            } else {
                card(rows, cx)
            })
    }

    fn render_agent_call(&self, i: usize, c: &Call, cx: &mut Context<Self>) -> AnyElement {
        let id = c.id;
        let mut line = format!(
            "{} \u{b7} {}",
            words::status_word(&c.status),
            since(c.created_at)
        );
        if c.on_behalf_of != self.me
            && let Some(name) = &c.on_behalf_name
        {
            line.push_str(&format!(" \u{b7} for {name}"));
        }
        let undo = c.can_undo.then(|| {
            let busy = self.settings.agents.pending.contains(&id);
            button(
                SharedString::from(format!("agent-undo-{i}")),
                "Undo",
                BtnKind::Secondary,
                busy,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.undo_agent_call(id, cx)))
        });
        let problem = c.problem.clone().filter(|_| c.status != "done");
        div()
            .p(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(prose(
                        c.summary.clone().unwrap_or_else(|| c.tool.clone()),
                        cx,
                    ))
                    .child(meta(line, cx))
                    .children(problem.map(|p| trouble(p, cx))),
            )
            .children(undo)
            .into_any_element()
    }
}
