//! What the agent screen does: load the chats and keep the shown one current while the reply is
//! written, send, stop, decide, undo, copy, and open what a card names. The server holds all of
//! it: only the message just sent shows before it is read back.
//!
//! Owns: `Tracklet::{enter_agent, watch_agent, send_agent_message, stop_agent, decide_in_chat,
//! undo_in_chat, copy_answer, start_agent_message, open_agent_issue, open_agent_project,
//! open_agent_link}`.
//! Entry points: `enter_agent` (the view switch) and the screen's controls.
//! Depends on: `services::api_chats`, `services::api_ai`.
use super::*;
use crate::app::Destination;
use crate::i18n;
use crate::services::api_chats::{Chat, Turn};
use crate::services::deep_link::DeepLink;
use gpui::{ClipboardItem, SharedString};
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

/// Between looks while a reply is being written.
const WRITING: Duration = Duration::new(0, 600_000_000);
/// While it waits for a person, or an answer could not be had.
const WAITING: Duration = Duration::from_secs(2);
/// Between looks at the list while some chat goes, and otherwise.
const LISTED_SOON: Duration = Duration::from_secs(3);
const LISTED_LATER: Duration = Duration::from_secs(30);

/// How near the end, in pixels, still counts as reading the end.
const NEAR: f32 = 80.;

/// The longest message the server takes, in bytes.
const LONGEST: usize = 8_000;

/// Where a link of the agent's words may lead outside the app.
const OUTSIDE: [&str; 3] = ["https://", "http://", "mailto:"];

impl Tracklet {
    /// The client of the agent endpoints.
    fn chat_api(&self) -> crate::api_client::ApiClient {
        #[cfg(test)]
        if let Some(api) = &self.agent.api {
            return api.clone();
        }
        self.settings_api()
    }

    /// The screen shows `chat` (`None`: a new one): fetch it and keep it current.
    pub(crate) fn enter_agent(
        &mut self,
        chat: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.agent.shown != chat {
            self.agent.chat.clear();
            self.agent.shown = chat;
            self.agent.problem = None;
        }
        self.agent.menu = false;
        self.agent.to_end = true;
        // A new chat starts in its box, and one just started goes on in it.
        if std::mem::take(&mut self.agent.refocus) || chat.is_none() {
            crate::app::focus_input(&self.agent.prompt, window, cx);
        }
        self.watch_agent(cx);
    }

    /// Look now, then again for as long as the screen shows.
    pub(crate) fn watch_agent(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        self.agent.visit += 1;
        let visit = self.agent.visit;
        if !self.agent.chats.loading {
            self.load_agent_chats(cx);
        }
        // Even a settled chat is read once more: it may have been written to elsewhere. An
        // answer still on its way may be older than what was just done, so it is dropped.
        if let Some(chat) = self.agent.shown {
            self.load_agent_chat(chat, cx);
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            // How long ago the list was asked for.
            let mut since_list = Duration::ZERO;
            loop {
                let Ok(wait) = this.update(cx, |t, _| t.agent_wait(visit)) else {
                    return;
                };
                let Some(wait) = wait else { return };
                cx.background_executor().timer(wait).await;
                since_list += wait;
                let alive = this.update(cx, |t, cx| {
                    if t.agent_wait(visit).is_none() {
                        return;
                    }
                    let list = since_list >= t.agent_list_every();
                    if list {
                        since_list = Duration::ZERO;
                    }
                    t.refresh_agent(list, cx);
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// How long until the next look of visit `visit`; `None` once it is over.
    fn agent_wait(&self, visit: u64) -> Option<Duration> {
        if !matches!(self.view, View::Agent(_)) || self.agent.visit != visit {
            return None;
        }
        let Some(_) = self.agent.shown else {
            return Some(self.agent_list_every());
        };
        let last = self.agent.chat_shown().and_then(|c| c.turns.last());
        Some(match last {
            Some(turn) if turn.status == "waiting" => WAITING,
            Some(turn) if turn.going() => WRITING,
            Some(_) => self.agent_list_every(),
            None if self.agent.chat.error.is_some() => WAITING,
            None => WRITING,
        })
    }

    fn agent_list_every(&self) -> Duration {
        let going = self.agent.chats.items.first().is_some_and(|list| {
            list.chats
                .iter()
                .any(|c| crate::services::api_ai::going(&c.status))
        });
        if going { LISTED_SOON } else { LISTED_LATER }
    }

    /// Ask for the chat shown while it can still change, and for the list when `list`. A request
    /// still on its way is waited for.
    fn refresh_agent(&mut self, list: bool, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        if list && !self.agent.chats.loading {
            self.load_agent_chats(cx);
        }
        // A chat the list says is going again was written to elsewhere.
        let listed_going = self.agent.chats.items.first().is_some_and(|l| {
            l.chats.iter().any(|c| {
                Some(c.id) == self.agent.shown && crate::services::api_ai::going(&c.status)
            })
        });
        let settled = !listed_going
            && self
                .agent
                .chat_shown()
                .is_some_and(|c| c.turns.last().is_some_and(|t| !t.going()));
        if let Some(chat) = self.agent.shown
            && !self.agent.chat.loading
            && !settled
        {
            self.load_agent_chat(chat, cx);
        }
        cx.notify();
    }

    fn load_agent_chats(&mut self, cx: &mut Context<Self>) {
        // The credits shown under the box move with what the chats use.
        self.load_billing(cx);
        let seq = self.agent.chats.begin();
        let fut = self.chat_api().ai_chats();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.agent.chats.finish(seq, res.map(|c| vec![c]));
                cx.notify();
            });
        })
        .detach();
    }

    fn load_agent_chat(&mut self, chat: Uuid, cx: &mut Context<Self>) {
        let seq = self.agent.chat.begin();
        let fut = self.chat_api().ai_chat(chat);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                if t.agent.shown == Some(chat) {
                    t.show_agent_chat(seq, res.map(|c| vec![Rc::new(c)]), cx);
                }
            });
        })
        .detach();
    }

    /// Take a chat as answered, following it unless the person scrolled up to read.
    fn show_agent_chat(
        &mut self,
        seq: u64,
        res: Result<Vec<Rc<Chat>>, String>,
        cx: &mut Context<Self>,
    ) {
        let follow = self.agent.to_end || self.agent_at_end();
        let was_going = self.agent.going().is_some();
        self.agent.chat.finish(seq, res);
        if follow {
            self.agent.scroll.scroll_to_bottom();
        }
        if self.agent.chat_shown().is_some() {
            self.agent.to_end = false;
        }
        if was_going && self.agent.going().is_none() {
            // The reply is whole: say so once, and the list's dot goes out.
            ui::announce(i18n::t(i18n::MAC_AGENT_ANSWERED));
            self.load_billing(cx);
            if !self.agent.chats.loading {
                self.load_agent_chats(cx);
            }
        }
        cx.notify();
    }

    /// Whether the end of the conversation is on screen, or as good as.
    pub(crate) fn agent_at_end(&self) -> bool {
        let scroll = &self.agent.scroll;
        f32::from(scroll.max_offset().y + scroll.offset().y) < NEAR
    }

    pub(super) fn agent_to_latest(&mut self, cx: &mut Context<Self>) {
        self.agent.scroll.scroll_to_bottom();
        cx.notify();
    }

    /// The message changed: the send button follows, and a long one keeps its end on screen.
    pub(super) fn agent_typed(&mut self, cx: &mut Context<Self>) {
        let input = self.agent.prompt.read(cx);
        if input.cursor_at_end() {
            self.agent.prompt_scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    /// Put `text` in the box and the keyboard with it, to be finished or sent.
    pub(super) fn start_agent_message(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.agent.prompt.update(cx, |input, cx| {
            input.set_text(text, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// Whether what is in the box can be sent now.
    pub(super) fn agent_can_send(&self, cx: &App) -> bool {
        !self.agent.sending
            && self.agent.going().is_none()
            && self.agent.unavailable().is_none()
            // Without the chat, whether it is answering is not known.
            && (self.agent.shown.is_none() || self.agent.chat_shown().is_some())
            && !self.agent.prompt.read(cx).text().trim().is_empty()
    }

    /// Send what the box holds to the chat shown, or start one with it.
    pub(crate) fn send_agent_message(&mut self, cx: &mut Context<Self>) {
        if !self.agent_can_send(cx) {
            return;
        }
        let field = self.agent.prompt.clone();
        let prompt = field.read(cx).text().trim().to_string();
        if prompt.len() > LONGEST {
            self.agent_trouble(i18n::t(i18n::MAC_AGENT_TOO_LONG).into());
            return cx.notify();
        }
        let from = self.agent.shown;
        self.agent.sending = true;
        self.agent.problem = None;
        let fut = self.chat_api().ai_send(prompt.clone(), from);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.agent.sending = false;
                match res {
                    Ok((run, chat)) => {
                        // What was typed meanwhile stays.
                        if field.read(cx).text().trim() == prompt {
                            field.update(cx, |i, cx| i.set_text("", cx));
                        }
                        t.show_sent(from, chat, Turn::sent(run, prompt, display_now_ms()), cx);
                    }
                    Err(e) => t.agent_trouble(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Show why something was refused, and say it.
    fn agent_trouble(&mut self, why: String) {
        ui::announce(&why);
        self.agent.problem = Some(why);
    }

    /// A message was taken: show it in its chat and go there, unless the person went elsewhere.
    fn show_sent(&mut self, from: Option<Uuid>, chat: Uuid, turn: Turn, cx: &mut Context<Self>) {
        if self.view != View::Agent(from) || self.agent.shown != from {
            return self.load_agent_chats(cx);
        }
        let known = self.agent.chat_shown().map(|c| Chat::clone(c));
        let mut shown = known.unwrap_or(Chat {
            id: chat,
            turns: vec![],
            batch: 0,
        });
        if !shown.turns.iter().any(|t| t.id == turn.id) {
            shown.turns.push(turn);
        }
        self.agent.shown = Some(chat);
        self.agent.to_end = true;
        let seq = self.agent.chat.begin();
        self.show_agent_chat(seq, Ok(vec![Rc::new(shown)]), cx);
        if from == Some(chat) {
            self.watch_agent(cx);
        } else {
            self.agent.refocus = true;
            // The next frame has the window the switch needs; it starts the watching.
            self.nav.pending_view = Some(View::Agent(Some(chat)));
            self.load_agent_chats(cx);
        }
    }

    /// A request about `id`: its button waits for the answer, which `done` turns into what to
    /// tell the person; the chat is then read again.
    fn chat_request<T: 'static>(
        &mut self,
        id: Uuid,
        fut: impl Future<Output = Result<T, String>> + 'static,
        cx: &mut Context<Self>,
        done: impl FnOnce(T) -> Option<&'static str> + 'static,
    ) {
        if !self.agent.pending.insert(id) {
            return;
        }
        self.agent.problem = None;
        let of = self.agent.shown;
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.agent.pending.remove(&id);
                match res {
                    Ok(answer) => {
                        if let Some(said) = done(answer) {
                            t.settings_toast(said);
                        }
                    }
                    // Said where it happened, not in a chat opened meanwhile.
                    Err(e) if t.agent.shown == of => t.agent_trouble(e),
                    Err(e) => t.settings_toast(e),
                }
                // Also reads a settled chat again: an undo changes it.
                t.watch_agent(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn stop_agent(&mut self, run: Uuid, cx: &mut Context<Self>) {
        let fut = self.chat_api().ai_cancel(run);
        self.chat_request(run, fut, cx, |()| None);
    }

    pub(super) fn decide_in_chat(
        &mut self,
        approval: Uuid,
        approve: bool,
        batch: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        let fut = self.chat_api().ai_decide(approval, approve, batch);
        self.chat_request(approval, fut, cx, |changed| {
            changed.then_some(i18n::t(i18n::MAC_AGENT_CHANGED))
        });
    }

    pub(super) fn undo_in_chat(&mut self, call: Uuid, cx: &mut Context<Self>) {
        let fut = self.chat_api().ai_undo(call);
        self.chat_request(call, fut, cx, |()| Some(i18n::t(i18n::MAC_AGENT_UNDONE)));
    }

    pub(super) fn copy_answer(&mut self, words: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(words));
        self.settings_toast(i18n::t(i18n::MAC_AGENT_ANSWER_COPIED));
        cx.notify();
    }

    /// Open the issue `identifier` names, over the chat.
    pub(super) fn open_agent_issue(
        &mut self,
        identifier: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.find_link_target(&DeepLink::Issue(identifier.to_string())) {
            Some(Destination::Issue(id)) => self.open_detail(id, window, cx),
            _ => {
                self.settings_toast(format!("{identifier} is not among the issues here"));
                cx.notify();
            }
        }
    }

    /// Open the project called `name`.
    pub(super) fn open_agent_project(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.find_link_target(&DeepLink::Project(name.to_string())) {
            Some(Destination::Page(view)) => self.set_view(view, window, cx),
            _ => {
                self.settings_toast(format!("{name} is not among the projects here"));
                cx.notify();
            }
        }
    }

    /// A link of the agent's words was clicked. Its text repeats what other people wrote, so it
    /// opens only an issue of this workspace, a web page or a mail address.
    pub(crate) fn open_agent_link(
        &mut self,
        url: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(identifier) = url.strip_prefix(answer::ISSUE) {
            self.open_agent_issue(identifier, window, cx);
        } else if OUTSIDE.iter().any(|scheme| url.starts_with(scheme)) {
            cx.open_url(url);
        }
    }

    /// The first thing asked in chat `chat`, which names it.
    pub(crate) fn agent_chat_title(&self, chat: Option<Uuid>) -> Option<String> {
        let id = chat?;
        let listed = self.agent.chats.items.first();
        let listed = listed.and_then(|l| l.chats.iter().find(|c| c.id == id));
        let title = listed.map(|c| c.title.clone()).or_else(|| {
            let open = self.agent.chat_shown().filter(|c| c.id == id)?;
            open.turns.first().map(|t| t.prompt.clone())
        })?;
        let line = title.split_whitespace().collect::<Vec<_>>().join(" ");
        Some(match line.char_indices().nth(48) {
            Some((cut, _)) => format!("{}\u{2026}", &line[..cut]),
            None => line,
        })
    }

    /// The link handler the screen's words are drawn with.
    pub(super) fn agent_links(&self, cx: &mut Context<Self>) -> ui::OpenLink {
        let view = cx.entity().downgrade();
        Rc::new(move |url: &str, window: &mut Window, cx: &mut App| {
            let url = SharedString::from(url.to_string());
            let _ = view.update(cx, |t, cx| t.open_agent_link(&url, window, cx));
        })
    }
}
