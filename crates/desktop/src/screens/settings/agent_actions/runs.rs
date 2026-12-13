//! Asking the agent for something, and what each run said, used and came to.
//!
//! Owns: `render_agent_runs`.
//! Entry points: called by `render_agent_actions_page`.
//! Depends on: `services::api_ai`, `words`.
use super::super::*;
use super::{meta, nothing, prose, since, trouble};
use crate::i18n;
use crate::screens::shared::agent_words as words;
use crate::services::api_ai::{AgentOverview, Run};
use gpui::Div;

impl Tracklet {
    pub(super) fn render_agent_runs(
        &mut self,
        page: &AgentOverview,
        cx: &mut Context<Self>,
    ) -> Div {
        let about = format!(
            "{} {}",
            i18n::t(i18n::MAC_INTEGRATIONS_RUNS_ABOUT),
            words::bounds(&page.rules.limits)
        );
        let mut section = div().child(section_head(
            i18n::t(i18n::MAC_INTEGRATIONS_ASK_THE_AGENT),
            Some(about.trim()),
            cx,
        ));
        section = match &page.runs_unavailable {
            Some(why) => section.child(card(
                vec![
                    div()
                        .p(px(12.))
                        .child(meta(
                            i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_RUNS_OFF), "why", why),
                            cx,
                        ))
                        .into_any_element(),
                ],
                cx,
            )),
            None => section.child(self.render_agent_prompt(cx)),
        };
        let rows: Vec<AnyElement> = page
            .runs
            .iter()
            .enumerate()
            .map(|(i, r)| self.render_agent_run(i, r, cx))
            .collect();
        if rows.is_empty() {
            return match &page.runs_unavailable {
                Some(_) => section,
                None => section
                    .child(nothing(i18n::t(i18n::MAC_INTEGRATIONS_NO_RUNS_YET), cx).mt(px(12.))),
            };
        }
        section.child(card(rows, cx).mt(px(12.)))
    }

    fn render_agent_prompt(&mut self, cx: &mut Context<Self>) -> Div {
        let starting = self.settings.agents.starting;
        let error = self.settings.agents.start_error.clone();
        let empty = self
            .settings
            .agent_prompt
            .input
            .read(cx)
            .text()
            .trim()
            .is_empty();
        let state = FieldState {
            error: error.is_some(),
            disabled: false,
        };
        let field = text_field(
            "agent-prompt",
            self.settings.agent_prompt.focused,
            &self.settings.agent_prompt.input,
            None,
            None,
            state,
            Some(76.),
            cx,
        )
        .when(ui::probes_enabled(), |d| {
            d.child(ui::probe("agent-prompt".to_string()))
        });
        let label = if starting {
            i18n::t(i18n::MAC_INTEGRATIONS_STARTING)
        } else {
            i18n::t(i18n::MAC_INTEGRATIONS_START)
        };
        let start = button(
            "agent-start",
            label,
            BtnKind::Primary,
            starting || empty,
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.start_agent_run(cx)));
        div()
            .flex()
            .flex_col()
            .child(field)
            .children(error.map(|e| field_error(e, cx)))
            .child(div().mt(px(8.)).flex().child(start))
    }

    fn render_agent_run(&self, i: usize, r: &Run, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let id = r.id;
        let open = self.settings.agents.open == Some(id);
        let mut line = format!(
            "{} \u{b7} {}",
            words::run_word(&r.status, r.stopped_by.as_deref()),
            since(r.created_at)
        );
        if let Some(cost) = r.cost_credits.and_then(words::cost) {
            line.push_str(&format!(" \u{b7} {cost}"));
        }
        let details = button(
            SharedString::from(format!("agent-run-{i}")),
            if open {
                i18n::t(i18n::MAC_INTEGRATIONS_HIDE)
            } else {
                i18n::t(i18n::MAC_INTEGRATIONS_DETAILS)
            },
            BtnKind::Ghost,
            false,
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_agent_run(id, cx)));
        let stop = r.going().then(|| {
            let busy = self.settings.agents.pending.contains(&id);
            button(
                SharedString::from(format!("agent-stop-{i}")),
                i18n::t(i18n::MAC_INTEGRATIONS_STOP),
                BtnKind::Secondary,
                busy,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.cancel_agent_run(id, cx)))
        });
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        ui::truncate_with_tooltip(
                            ("agent-prompt-of", i),
                            r.prompt.clone(),
                            t.text.body,
                        )
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text),
                    )
                    .child(meta(line, cx))
                    .children(r.summary.clone().map(|s| prose(s, cx)))
                    .children(r.problem.clone().map(|p| trouble(p, cx))),
            )
            .child(details)
            .children(stop);
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(head)
            .children(open.then(|| self.render_agent_run_detail(cx)))
            .into_any_element()
    }

    fn render_agent_run_detail(&self, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let detail = &self.settings.agents.detail;
        let block = div()
            .pt(px(8.))
            .border_t_1()
            .border_color(t.colors.border_subtle)
            .flex()
            .flex_col()
            .gap(px(4.));
        let open = self.settings.agents.open;
        let Some(run) = detail.items.first().filter(|d| Some(d.id) == open) else {
            return match &detail.error {
                Some(e) => block.child(trouble(e.clone(), cx)),
                None => block.child(meta(i18n::t(i18n::MAC_INTEGRATIONS_LOADING), cx)),
            };
        };
        let said = run.said.iter().map(|(role, text)| {
            let who = if role == "user" {
                i18n::t(i18n::MAC_INTEGRATIONS_YOU)
            } else {
                i18n::t(i18n::MAC_INTEGRATIONS_AGENT)
            };
            meta(format!("{who}: {text}"), cx).text_color(t.colors.text_secondary)
        });
        block.child(meta(words::usage(run), cx)).children(said)
    }
}
