//! Drawing of the agent screen: the list of chats (`history`), the page of a new chat (`start`),
//! the conversation (`conversation`, one `turn` per message), its `steps` and `cards`, and the
//! message box (`composer`).
//!
//! Owns: render helpers private to the screen. Not allowed: requests.
mod cards;
mod composer;
mod conversation;
mod history;
mod start;
mod steps;
mod turn;
