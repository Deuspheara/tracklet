//! The open document page: its editors, the local replica of the text, and the side panel.
//! Owns: plain data types (no rendering).
use gpui::{Entity, ScrollHandle, Subscription};
use model::richtext::RichDoc;
use ui::TextInput;
use uuid::Uuid;

/// Where a new document goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DocHome {
    pub team: Option<Uuid>,
    pub project: Option<Uuid>,
    pub issue: Option<Uuid>,
}

/// What the side panel of a document shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DocPanel {
    Comments,
    History,
}

pub struct DocPage {
    pub id: Uuid,
    pub title: Entity<TextInput>,
    pub body: Entity<TextInput>,
    pub rich: RichDoc,
    /// Last content merged from the pool, and edits not yet sent.
    pub seen: Vec<u8>,
    pub pending: Vec<Vec<u8>>,
    pub flush_gen: u64,
    pub title_gen: u64,
    /// The comment being written, the passage it is about and the thread it answers.
    pub comment: Entity<TextInput>,
    pub quote: Option<(String, i64)>,
    pub reply_to: Option<Uuid>,
    pub panel: DocPanel,
    pub show_resolved: bool,
    /// The version being looked at instead of the text.
    pub preview: Option<Uuid>,
    /// The actions menu beside the name is open.
    pub menu: bool,
    pub scroll: ScrollHandle,
    pub panel_scroll: ScrollHandle,
    pub _subs: Vec<Subscription>,
}
