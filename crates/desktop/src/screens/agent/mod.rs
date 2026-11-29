//! The agent screen: chats with the agent. A new one starts from one prompt box in the middle of
//! the page; an open one shows what was asked, the reasoning and the answer as they are written,
//! each tool step, cards for what was found, and the approvals and undo in place. The record of
//! changes and the admin's rules stay on the settings page "Agent actions". A chat is shown to
//! its owner only (the server sees to it).
//!
//! Owns: `Tracklet::render_agent`, `AgentUi`. Parts: `parts` (drawing), `actions`, `state`,
//! `answer` (the agent's Markdown), `results` (which card), `words` (wording), `capture`.
//! Entry points: `render_agent` (root view), `render_agent_actions` (location bar),
//! `enter_agent` (view switch).
//! Depends on: `services::{api_chats, api_ai}`, `shared::{approval, agent_words, remote}`.
//! Never loads a picture or raw markup from the agent's text.
use super::*;
use crate::screens::shared::agent_words;

mod actions;
mod answer;
mod capture;
mod parts;
mod results;
mod state;
mod words;

pub use state::AgentUi;
pub(crate) use state::BlockKey;

/// Below this page width the list of chats leaves its column for a menu in the location bar.
const BESIDE_FROM: f32 = 760.;

impl Tracklet {
    /// Whether the page is wide enough for the list of chats beside the conversation.
    fn agent_chats_beside(&self) -> bool {
        let page = self.nav.win_w - self.nav.sidebar_width_now() - 2. * metrics::INSET;
        page >= BESIDE_FROM
    }

    pub(crate) fn agent_track_focus(&mut self, window: &Window, cx: &App) {
        self.agent.focused = self.agent.prompt.read(cx).is_focused(window);
    }

    pub(crate) fn render_agent(
        &mut self,
        chat: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let beside = self
            .agent_chats_beside()
            .then(|| self.render_agent_history(cx));
        let main = match chat {
            Some(_) => self.render_agent_conversation(cx),
            None => self.render_agent_start(cx),
        };
        div()
            .id("agent")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .children(beside)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(main),
            )
            .into_any_element()
    }
}
