//! `--route issue --state description-history`: the open issue's description edited three times
//! (by an agent, then two people), one entry each in the activity; `description-version`: the
//! dialog of the agent's edit, with what it changed (TRK-209).
//!
//! Owns: `edited_issue`. Called from `issue_states`. Not allowed: window creation or saving.
use crate::app::Tracklet;
use crate::data::{description_versions, display_now_ms};
use gpui::Window;
use model::*;
use uuid::Uuid;

const TEXTS: [&str; 4] = [
    "Sync stalls after a reconnect.\n\nSteps:\n1. Open the app offline\n2. Edit a few issues\n3. Reconnect",
    "Sync stalls after a reconnect on a flaky network.\n\nSteps:\n1. Open the app offline\n2. Edit a few issues\n3. Reconnect and watch the sync indicator\n\nExpected: the queue drains within 5 s.",
    "Sync stalls after a reconnect on a flaky network.\n\nSteps:\n1. Open the app offline\n2. Edit a few issues\n3. Reconnect and watch the sync indicator\n\nExpected: the queue drains within 5 s.\nActual: it waits for the next poll.",
    "Sync stalls after a reconnect on a flaky network.\n\nSteps:\n1. Open the app offline\n2. Edit a few issues\n3. Reconnect and watch the sync indicator\n\nExpected: the queue drains within 2 s.\nActual: it waits for the next poll.",
];

/// Give issue `open` its original text and three edits; with `dialog`, open the first edit.
pub(super) fn edited_issue(
    t: &mut Tracklet,
    open: Uuid,
    dialog: bool,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) {
    window.focus(&t.focus, cx);
    let (team, creator, born) = t.sync.read(|c| {
        let r = c.pool.get(ModelKind::Issue, open);
        (
            r.and_then(|r| r.id_field("team_id")).unwrap_or_default(),
            r.and_then(|r| r.id_field("creator_id")).unwrap_or_default(),
            r.map_or(0, |r| r.int("created_at")),
        )
    });
    // Agents first, then people, in a stable order.
    let mut users: Vec<(bool, String, Uuid)> = t
        .lookup
        .users
        .values()
        .map(|u| (!u.is_agent, u.name.clone(), u.id))
        .collect();
    users.sort();
    let mut authors = vec![creator];
    authors.extend(users.iter().map(|u| u.2).filter(|u| *u != creator).take(3));
    let now = display_now_ms();
    let ops = TEXTS
        .iter()
        .zip(authors)
        .enumerate()
        .map(|(i, (text, author))| {
            let at = if i == 0 {
                born
            } else {
                now - (4 - i as i64) * 3_600_000
            };
            let row = IssueDescriptionVersion {
                id: Uuid::from_u128(0x7d10 + i as u128),
                team_id: team,
                issue_id: open,
                author_id: author,
                text: text.to_string(),
                created_at: at,
                updated_at: if i == 0 { at } else { at + 120_000 },
            };
            protocol::Op::Insert {
                model: ModelKind::IssueDescriptionVersion,
                id: row.id,
                fields: row.to_fields(),
            }
        })
        .collect();
    t.mutate(ops, cx);
    if dialog {
        let first = t
            .sync
            .read(|c| description_versions(&c.pool, open).first().map(|v| v.id));
        if let Some(v) = first {
            t.open_description_version(open, v, cx);
        }
    } else if let Some(d) = &t.detail {
        d.scroll.scroll_to_bottom();
    }
}
