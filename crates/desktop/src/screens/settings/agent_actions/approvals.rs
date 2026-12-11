//! What waits for a person's decision, and what agents changed, with its undo.
//!
//! Owns: `render_agent_{approvals,changes}`.
//! Entry points: called by `render_agent_actions_page`.
//! Depends on: `services::api_ai`, `words`.
use super::super::*;
use super::{meta, nothing, prose, since, trouble};
use crate::i18n;
use crate::screens::shared::agent_words as words;
use crate::screens::shared::approval::ApprovalLook;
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
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_WAITING_FOR_APPROVAL),
                None,
                cx,
            ))
            .child(if rows.is_empty() {
                nothing(i18n::t(i18n::MAC_INTEGRATIONS_NOTHING_IS_WAITING), cx)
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
        let look = ApprovalLook {
            index: i,
            most,
            busy: self.settings.agents.pending.contains(&id),
        };
        div()
            .p(px(12.))
            .child(
                self.render_approval(a, look, cx, move |this, approve, batch, cx| {
                    this.decide_approval(id, approve, batch, cx)
                }),
            )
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
                i18n::t(i18n::MAC_INTEGRATIONS_CHANGES),
                Some(i18n::t(
                    i18n::MAC_INTEGRATIONS_MADE_THROUGH_AGENTS_NEWEST_FIRST,
                )),
                cx,
            ))
            .child(if rows.is_empty() {
                nothing(i18n::t(i18n::MAC_INTEGRATIONS_NOTHING_YET), cx)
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
                i18n::t(i18n::MAC_INTEGRATIONS_UNDO),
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
