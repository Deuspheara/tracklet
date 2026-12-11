//! The hover on a status: how long the issue has had each status it has been in.
//!
//! Owns: `status_time_tip`, `Tracklet::status_times`. Entry points: the status of list rows,
//! board cards (`inline_edit`) and the detail properties rail.
//! Depends on: `data::activity`; history is loaded when the hover first appears.
use super::*;
use crate::i18n;
use gpui::{AnyView, SharedString, WeakEntity};

impl Tracklet {
    /// `(status, time held)` for `issue`, oldest status first. Until its history is here, an
    /// issue that has moved shows only the status it has now.
    pub(crate) fn status_times(&self, issue: Uuid) -> Vec<(SharedString, SharedString)> {
        let now = display_now_ms();
        let l = self.lookup.clone();
        let spent = self.sync.read(|c| {
            let Some(row) = c.pool.get(ModelKind::Issue, issue) else {
                return vec![];
            };
            let history: Vec<&Row> = c
                .pool
                .by_index(ModelKind::IssueHistory, "issue_id", issue)
                .collect();
            let since = l.activity.of(row).state_since;
            let loaded = history.iter().any(|h| h.str("field") == "state_id");
            match row.id_field("state_id") {
                Some(state) if !loaded && since > row.int("created_at") => {
                    vec![(state, now - since)]
                }
                _ => time_in_statuses(row, history, now),
            }
        });
        spent
            .into_iter()
            .map(|(state, ms)| {
                let name = l
                    .states
                    .get(&state)
                    .map_or(i18n::t(i18n::MAC_SERVICES_REMOVED_STATUS), |s| {
                        s.name.as_str()
                    });
                (name.to_string().into(), duration_text(ms).into())
            })
            .collect()
    }
}

/// Tooltip builder for the status of `issue`: `title` (with its shortcut) over the time spent in
/// each status.
pub(crate) fn status_time_tip(
    app: WeakEntity<Tracklet>,
    issue: Uuid,
    title: &'static str,
    key: Option<&'static str>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let source = app.clone();
    let tip = ui::table_tip(title, key, move |cx| {
        source
            .upgrade()
            .map(|a| a.read(cx).status_times(issue))
            .unwrap_or_default()
    });
    move |window, cx| {
        app.update(cx, |t, _| {
            t.sync.want(ModelKind::IssueHistory, "issue_id", issue)
        })
        .ok();
        tip(window, cx)
    }
}
