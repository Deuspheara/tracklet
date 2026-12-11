//! The agent actions settings page: what waits for a person, runs, what agents changed (and
//! its undo) and, for admins, the workspace's rules and limits.
//!
//! Owns: `Tracklet::render_agent_actions_page`. Parts: `approvals` (what waits, and what was
//! changed), `runs`, `rules` (rules, limits and the limit dialog), `actions`, `state`,
//! `capture`.
//! Entry points: `render_agent_actions_page` (from `settings/mod.rs`).
//! Depends on: `widgets`, `services::api_ai`, `shared::{approval, agent_words}`.
use super::*;
use crate::i18n;
use gpui::Div;

mod actions;
mod approvals;
mod capture;
mod rules;
mod runs;
mod state;

pub use state::AgentActions;

/// Quiet text under a title.
fn meta(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .text_size(t.text.small)
        .line_height(px(18.))
        .text_color(t.colors.text_meta)
        .child(text.into())
}

/// What something says, wrapped over as many lines as it takes.
fn prose(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .min_w_0()
        .text_size(t.text.body)
        .line_height(px(20.))
        .text_color(t.colors.text)
        .child(text.into())
}

fn trouble(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = theme(cx);
    meta(text, cx).text_color(t.colors.danger)
}

/// A card with one line saying there is nothing.
fn nothing(text: &'static str, cx: &App) -> Div {
    let t = theme(cx);
    let line = div()
        .px(px(12.))
        .py(px(12.))
        .text_size(t.text.body)
        .text_color(t.colors.text_meta)
        .child(text);
    card(vec![line.into_any_element()], cx)
}

/// i18n::t(i18n::MAC_INTEGRATIONS_JUST_NOW), "5m ago".
fn since(at_ms: i64) -> String {
    match crate::data::ago(at_ms).as_str() {
        "now" => i18n::t(i18n::MAC_INTEGRATIONS_JUST_NOW).into(),
        ago => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_AGO), "time", ago),
    }
}

impl Tracklet {
    pub(crate) fn render_agent_actions_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let intro = div()
            .mt(px(8.))
            .text_size(t.text.body)
            .line_height(px(20.))
            .text_color(t.colors.text_meta)
            .child(i18n::t(i18n::MAC_INTEGRATIONS_WHAT_AGENTS_ASK_TO_DO_FOR));
        let list = self.settings.agents.overview.clone();
        let status = self.render_remote_status(
            &list,
            i18n::t(i18n::MAC_INTEGRATIONS_AGENT_ACTIONS),
            SettingsPage::AgentActions,
            cx,
        );
        let mut body = div().child(intro).children(status);
        if let Some(page) = self.settings.agents.current().cloned() {
            // Asking comes first; what waits for a decision follows it.
            body = body
                .child(self.render_agent_runs(&page, cx))
                .child(self.render_agent_approvals(&page, cx))
                .child(self.render_agent_changes(&page, cx));
            if self.settings_my_role() >= ROLE_ADMIN {
                body = body.child(self.render_agent_rules(&page.rules, cx));
            }
        }
        self.render_settings_frame(
            i18n::t(i18n::MAC_INTEGRATIONS_AGENT_ACTIONS2),
            true,
            body.into_any_element(),
            cx,
        )
    }
}
