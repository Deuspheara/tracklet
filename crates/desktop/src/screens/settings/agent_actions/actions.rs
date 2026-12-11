//! What the agent actions page does: load and look again while open, decide, undo, start and
//! stop runs, and change the rules. The server holds all of it: nothing shows before it answers,
//! except a switch.
//!
//! Owns: `Tracklet::{load_agent_actions, decide_approval, undo_agent_call, start_agent_run,
//! cancel_agent_run, toggle_agent_run, set_agent_rules, open_agent_limit, submit_agent_limit}`.
//! Entry points: `settings_load_remote` (page entry) and the page's controls.
//! Depends on: `services::api_ai`.
use super::super::*;
use crate::i18n;
use crate::screens::shared::agent_words as words;
use crate::services::api_ai::RulesChange;
use std::future::Future;
use std::time::Duration;

const PAGE: SettingsPage = SettingsPage::AgentActions;
/// Between looks while a run is going, and otherwise.
const SOON: Duration = Duration::from_secs(3);
const LATER: Duration = Duration::from_secs(15);

impl Tracklet {
    /// The client of the agent endpoints.
    fn agents_api(&self) -> ApiClient {
        #[cfg(test)]
        if let Some(api) = &self.settings.agents.api {
            return api.clone();
        }
        self.settings_api()
    }

    /// Fetch the page and keep it current while it is shown.
    pub(crate) fn load_agent_actions(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        self.settings.agents.visit += 1;
        self.settings.agents.start_error = None;
        self.refresh_agent_actions(cx);
        let visit = self.settings.agents.visit;
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.update(cx, |t, _| {
                    let here = t.view == View::Settings(PAGE) && t.settings.agents.visit == visit;
                    here.then(|| {
                        if t.settings.agents.moving() {
                            SOON
                        } else {
                            LATER
                        }
                    })
                }) else {
                    return;
                };
                let Some(wait) = wait else { return };
                cx.background_executor().timer(wait).await;
                let alive = this.update(cx, |t, cx| {
                    if t.view == View::Settings(PAGE) && t.settings.agents.visit == visit {
                        t.refresh_agent_actions(cx);
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// After a request's answer: read the page again, unless the person has left it meanwhile.
    fn refresh_agent_actions_if_shown(&mut self, cx: &mut Context<Self>) {
        if self.view == View::Settings(PAGE) {
            self.refresh_agent_actions(cx);
        }
    }

    /// Read the page again, and the open run while it goes.
    pub(crate) fn refresh_agent_actions(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        let seq = self.settings.agents.overview.begin();
        let fut = self.agents_api().ai_overview();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                let overview = &mut t.settings.agents.overview;
                overview.finish(seq, res.map(|o| vec![o]));
                cx.notify();
            });
        })
        .detach();
        if let Some(run) = self.settings.agents.open {
            // Once it ended it says nothing more.
            let done = self.settings.agents.detail.items.first();
            if !done.is_some_and(|d| d.id == run && !crate::services::api_ai::going(&d.status)) {
                self.load_agent_run(run, cx);
            }
        }
        cx.notify();
    }

    fn load_agent_run(&mut self, run: Uuid, cx: &mut Context<Self>) {
        let seq = self.settings.agents.detail.begin();
        let fut = self.agents_api().ai_run(run);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.agents.detail.finish(seq, res.map(|d| vec![d]));
                cx.notify();
            });
        })
        .detach();
    }

    /// Show what a run said, or put it away.
    pub(crate) fn toggle_agent_run(&mut self, run: Uuid, cx: &mut Context<Self>) {
        let agents = &mut self.settings.agents;
        // Answers still on their way are for another opening: they are dropped.
        agents.detail.remove(|_| true);
        agents.open = (agents.open != Some(run)).then_some(run);
        if agents.open.is_some() && self.settings.remote_enabled {
            self.load_agent_run(run, cx);
        }
        cx.notify();
    }

    /// A request about the row `id`: its buttons wait for the answer, which `done` turns into
    /// what to tell the person; the page is then read again.
    fn agent_request<T: 'static>(
        &mut self,
        id: Uuid,
        fut: impl Future<Output = Result<T, String>> + 'static,
        cx: &mut Context<Self>,
        done: impl FnOnce(T) -> Option<&'static str> + 'static,
    ) {
        if !self.settings.agents.pending.insert(id) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.agents.pending.remove(&id);
                match res {
                    Ok(answer) => {
                        if let Some(said) = done(answer) {
                            t.settings_toast(said);
                        }
                    }
                    Err(e) => t.settings_toast(e),
                }
                t.refresh_agent_actions_if_shown(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn decide_approval(
        &mut self,
        approval: Uuid,
        approve: bool,
        batch: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        let fut = self.agents_api().ai_decide(approval, approve, batch);
        self.agent_request(approval, fut, cx, |changed| {
            changed.then_some(i18n::t(
                i18n::MAC_INTEGRATIONS_IT_CHANGED_SINCE_IT_WAS_SHOWN,
            ))
        });
    }

    pub(crate) fn undo_agent_call(&mut self, call: Uuid, cx: &mut Context<Self>) {
        let fut = self.agents_api().ai_undo(call);
        self.agent_request(call, fut, cx, |()| {
            Some(i18n::t(i18n::MAC_INTEGRATIONS_UNDONE))
        });
    }

    pub(crate) fn cancel_agent_run(&mut self, run: Uuid, cx: &mut Context<Self>) {
        // The open run is read again: it ends now.
        self.settings.agents.detail.remove(|_| true);
        let fut = self.agents_api().ai_cancel(run);
        self.agent_request(run, fut, cx, |()| None);
    }

    /// Ask the agent for what the field holds.
    pub(crate) fn start_agent_run(&mut self, cx: &mut Context<Self>) {
        let field = self.settings.agent_prompt.input.clone();
        let prompt = field.read(cx).text().trim().to_string();
        if prompt.is_empty() || self.settings.agents.starting {
            return;
        }
        self.settings.agents.starting = true;
        self.settings.agents.start_error = None;
        let fut = self.agents_api().ai_start(prompt.clone());
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.agents.starting = false;
                match res {
                    Ok(()) => {
                        // What was typed meanwhile stays.
                        if field.read(cx).text().trim() == prompt {
                            field.update(cx, |i, cx| i.set_text("", cx));
                        }
                        t.refresh_agent_actions(cx);
                    }
                    Err(e) => t.settings.agents.start_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// An admin's change to the rules: a switch shows it at once.
    pub(crate) fn set_agent_rules(&mut self, change: RulesChange, cx: &mut Context<Self>) {
        let Some(rules) = self.settings.agents.current().map(|o| o.rules.clone()) else {
            return;
        };
        self.settings.agents.overview.edit(|items| {
            for rules in items.iter_mut().map(|o| &mut o.rules) {
                match &change {
                    RulesChange::Enabled(on) => rules.enabled = *on,
                    RulesChange::ConfirmWrites(on) => rules.confirm_writes = *on,
                    RulesChange::PullRequests(access) => rules.pull_requests = *access,
                    RulesChange::LinkWithoutApproval(on) => {
                        rules.link_without_approval = Some(*on);
                    }
                    RulesChange::Limit(..) => {}
                }
            }
        });
        cx.notify();
        if !self.settings.remote_enabled {
            return;
        }
        let fut = self.agents_api().ai_set_rules(&rules, change);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                if let Err(e) = res {
                    t.settings_toast(i18n::fill(
                        i18n::t(i18n::MAC_INTEGRATIONS_NOT_SAVED),
                        "error",
                        e,
                    ));
                }
                // The server's rules are the truth.
                t.refresh_agent_actions_if_shown(cx);
            });
        })
        .detach();
    }

    /// The dialog that changes one limit.
    pub(crate) fn open_agent_limit(
        &mut self,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rules = self.settings.agents.current().map(|o| &o.rules);
        let (Some(kind), Some(limit)) = (words::limit_kind(key), rules.and_then(|r| r.limit(key)))
        else {
            return;
        };
        let value = words::typed(kind, limit.value);
        self.settings.error = None;
        self.settings.busy = false;
        self.settings.menu = None;
        self.settings.dialog = Some(Dialog::AgentLimit(key));
        let field = self.settings.limit_value.input.clone();
        field.update(cx, |i, cx| {
            i.set_text(&value, cx);
            i.focus(window, cx);
        });
        cx.notify();
    }

    /// Save the dialog: what was typed, or (emptied) the default.
    pub(crate) fn submit_agent_limit(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let text = self.settings.limit_value.input.read(cx).text().to_string();
        let rules = self.settings.agents.current().map(|o| &o.rules);
        let (Some(kind), Some(limit)) = (words::limit_kind(key), rules.and_then(|r| r.limit(key)))
        else {
            return self.close_settings_dialog(cx);
        };
        let value = if text.trim().is_empty() {
            None
        } else {
            match words::read(kind, limit, &text) {
                Ok(value) => Some(value),
                Err(why) => {
                    self.settings.error = Some(why);
                    return cx.notify();
                }
            }
        };
        self.reset_agent_limit(key, value, cx);
    }

    /// Set one limit (`None`: the default) and close the dialog.
    pub(crate) fn reset_agent_limit(
        &mut self,
        key: &'static str,
        value: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        self.close_settings_dialog(cx);
        self.set_agent_rules(RulesChange::Limit(key.into(), value), cx);
    }
}
