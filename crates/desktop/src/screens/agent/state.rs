//! State of the agent screen: the chats as last listed, the chat shown, the message being
//! written, what is folded open and where the conversation is scrolled.
//!
//! Owns: `AgentUi`, `BlockKey`. Entry points: `AgentUi::new`, `AgentUi::chat_shown`.
//! Not allowed: rendering or requests (`actions`).
use crate::app::Tracklet;
use crate::i18n;
use crate::screens::shared::remote::Remote;
use crate::services::api_chats::{Chat, Chats};
use gpui::{AppContext as _, Context, Entity, ScrollHandle, Subscription, Window};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use ui::{TextInput, TextInputEvent};
use uuid::Uuid;

/// One block of a reply: the turn it is in and its place there (blocks are only ever added at
/// the end).
pub type BlockKey = (Uuid, usize);

/// The agent screen.
pub struct AgentUi {
    /// At most one answer: the person's chats.
    pub chats: Remote<Chats>,
    /// At most one: the chat `shown` (shared with the frame that draws it).
    pub chat: Remote<Rc<Chat>>,
    /// The chat the slot above holds or fetches.
    pub shown: Option<Uuid>,
    /// The box a message is written in.
    pub prompt: Entity<TextInput>,
    pub focused: bool,
    /// A message is on its way.
    pub sending: bool,
    /// Why the last message, stop, verdict or undo was refused.
    pub problem: Option<String>,
    /// Runs, calls and approvals a request is under way for: their buttons wait.
    pub pending: BTreeSet<Uuid>,
    /// Steps and thoughts the person opened or closed; the others follow their default.
    pub chosen: BTreeMap<BlockKey, bool>,
    /// Issue cards showing all their rows.
    pub all_rows: BTreeSet<BlockKey>,
    /// The conversation's.
    pub scroll: ScrollHandle,
    /// The scroll of the message box, when it holds more lines than it shows.
    pub prompt_scroll: ScrollHandle,
    /// Go to the end once the chat is there (it was just opened, or just written to).
    pub to_end: bool,
    /// The chat just started takes the keyboard back to the message box.
    pub refocus: bool,
    /// Counts visits: the looking again of an earlier one stops.
    pub visit: u64,
    /// The list of chats as a menu, where there is no room beside the conversation.
    pub menu: bool,
    /// Tests point the screen at a stand-in server.
    #[cfg(test)]
    pub api: Option<crate::api_client::ApiClient>,
    _sub: Subscription,
}

impl AgentUi {
    pub fn new(window: &mut Window, cx: &mut Context<Tracklet>) -> Self {
        let prompt = cx.new(|cx| {
            TextInput::new(cx, "", true)
                .sending_on_enter()
                .tab_stop()
                .named(i18n::t(i18n::MAC_AGENT_MESSAGE))
        });
        let sub = cx.subscribe_in(
            &prompt,
            window,
            |this: &mut Tracklet, _, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Changed { .. } => this.agent_typed(cx),
                TextInputEvent::Submit => this.send_agent_message(cx),
                TextInputEvent::Cancel => window.focus(&this.focus, cx),
                TextInputEvent::Blur => {}
            },
        );
        AgentUi {
            chats: Default::default(),
            chat: Default::default(),
            shown: None,
            prompt,
            focused: false,
            sending: false,
            problem: None,
            pending: Default::default(),
            chosen: Default::default(),
            all_rows: Default::default(),
            scroll: ScrollHandle::new(),
            prompt_scroll: ScrollHandle::new(),
            to_end: false,
            refocus: false,
            visit: 0,
            menu: false,
            #[cfg(test)]
            api: None,
            _sub: sub,
        }
    }

    /// The chat on screen, once the server has said it.
    pub fn chat_shown(&self) -> Option<&Rc<Chat>> {
        self.chat.items.first().filter(|c| Some(c.id) == self.shown)
    }

    /// The run that may still do something, if the chat on screen has one.
    pub fn going(&self) -> Option<Uuid> {
        let last = self.chat_shown()?.turns.last()?;
        last.going().then_some(last.id)
    }

    /// Why nothing can be asked here, if nothing can.
    pub fn unavailable(&self) -> Option<&str> {
        self.chats.items.first()?.unavailable.as_deref()
    }
}
