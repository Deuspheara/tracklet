//! Teams settings pages: teams list, team detail and the workflow-state editor.
//!
//! Owns: `teams_page`, `state_usage`, `KINDS`.
//! Entry points: `teams_page` (dispatched from `settings/mod.rs`).
//! Depends on: `list`, `workflow_states`, `estimates`, `automations`, `dialogs`.
mod automations;
mod cycle_auto;
mod dialogs;
mod estimates;
mod list;
mod look;
mod members;
mod recurring;
mod triage;
mod workflow_states;

#[cfg(test)]
pub(crate) use automations::Automation;

use super::labels::hex_of;
use super::*;
use crate::i18n;

/// `KINDS` constant.
pub(crate) const KINDS: [(&str, i64); 5] = [
    ("Backlog", STATE_BACKLOG),
    ("Todo", STATE_TODO),
    ("In Progress", STATE_STARTED),
    ("Done", STATE_DONE),
    ("Canceled", STATE_CANCELED),
];

/// The label of a kind of `KINDS` in the reader's language.
fn state_kind_label(english: &'static str, kind: i64) -> &'static str {
    let msg = match kind {
        STATE_BACKLOG => i18n::MAC_SETTINGS_KIND_BACKLOG,
        STATE_TODO => i18n::MAC_SETTINGS_KIND_TODO,
        STATE_STARTED => i18n::MAC_SETTINGS_KIND_IN_PROGRESS,
        STATE_DONE => i18n::MAC_SETTINGS_KIND_DONE,
        STATE_CANCELED => i18n::MAC_SETTINGS_KIND_CANCELED,
        _ => return english,
    };
    i18n::t(msg)
}

impl Tracklet {
    /// State usage.
    pub(crate) fn count_state_usage(&self, state: Uuid) -> usize {
        self.sync
            .read(|c| c.pool.by_index(ModelKind::Issue, "state_id", state).count())
    }

    /// Teams page.
    pub(crate) fn render_teams_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        match self
            .settings
            .team_sel
            .filter(|t| self.lookup.team(*t).is_some())
        {
            Some(t) => self.render_team_detail(t, cx),
            None => self.render_teams_list(cx),
        }
    }
}
