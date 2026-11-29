//! Flattened, render-ready data of one issue row (shared by list, board, inbox, search).
//!
//! Owns: `RowData`, `PROJECT_ICONS`, `Tracklet::row_data`, `header_color`.
//! Entry points: `Tracklet::row_data`.
//! Depends on: `data::Lookup`, `sync_client` pool.
use super::*;

/// `RowData` state.
#[derive(Clone)]
pub(crate) struct RowData {
    pub id: Uuid,
    pub ident: String,
    pub title: String,
    pub kind: i64,
    pub color: Hsla,
    pub priority: i64,
    pub assignee: Option<(String, bool)>,
    pub labels: Vec<(String, Hsla)>,
    pub due: Option<i64>,
    /// Estimate as the team's scale writes it ("5", "M").
    pub estimate: Option<String>,
    pub pending_number: bool,
    /// (project name, colour, icon name)
    pub project: Option<(String, Hsla, &'static str)>,
    /// (done, total) sub-issues
    pub subs: Option<(usize, usize)>,
    pub parent: Option<String>,
    /// An unfinished issue blocks this one (shown as a small badge).
    pub blocked: bool,
    /// Created day (days since epoch), shown in the date column.
    pub created: i64,
    /// Day of the last change.
    pub updated: i64,
    /// Since when (ms) the issue has had its status.
    pub state_since: i64,
}

/// Project glyphs cycled by project position (the model has no icon field).
pub(crate) const PROJECT_ICONS: [&str; 4] = ["lightbulb", "rocket", "chart-line", "box"];

impl Tracklet {
    /// Row data.
    pub(crate) fn row_data(&self, c: &sync_client::ClientCore, id: Uuid) -> Option<RowData> {
        let r = c.pool.get(ModelKind::Issue, id)?;
        let l = &self.lookup;
        let st = r.id_field("state_id").and_then(|s| l.states.get(&s));
        Some(RowData {
            id,
            ident: l.identifier(r),
            title: r.str("title").to_string(),
            kind: st.map_or(1, |s| s.kind),
            color: st.map_or(gpui::transparent_black(), |s| s.color),
            priority: r.int("priority"),
            assignee: r
                .id_field("assignee_id")
                .and_then(|a| l.users.get(&a))
                .map(|u| (u.name.clone(), u.is_agent)),
            labels: r
                .ids("label_ids")
                .iter()
                .filter_map(|x| l.labels.get(x))
                .take(3)
                .map(|x| (x.name.clone(), x.color))
                .collect(),
            due: r.get("due_date").and_then(Value::as_int),
            estimate: r.get("estimate").and_then(Value::as_int).map(|v| {
                let team = r.id_field("team_id");
                let scale = EstimateScale::from_env().unwrap_or_else(|| {
                    team.and_then(|t| c.pool.get(ModelKind::TeamEstimate, team_estimate_id(t)))
                        .map_or_else(EstimateScale::default, |s| {
                            EstimateScale::from_model(s.int("scale"))
                        })
                });
                scale.short(v)
            }),
            pending_number: r.int("number") == 0,
            project: r
                .id_field("project_id")
                .and_then(|p| l.projects.iter().position(|x| x.id == p))
                .map(|i| {
                    let p = &l.projects[i];
                    (
                        p.name.clone(),
                        p.color,
                        PROJECT_ICONS[i % PROJECT_ICONS.len()],
                    )
                }),
            subs: {
                let mut total = 0;
                let mut done = 0;
                let children = c.pool.by_index(ModelKind::Issue, "parent_id", id);
                for ch in children.filter(|ch| !is_trashed(&c.pool, ch.id)) {
                    total += 1;
                    let k = ch
                        .id_field("state_id")
                        .and_then(|s| l.states.get(&s))
                        .map_or(1, |s| s.kind);
                    if k >= STATE_DONE {
                        done += 1;
                    }
                }
                (total > 0).then_some((done, total))
            },
            parent: r
                .id_field("parent_id")
                .and_then(|p| live_issue(&c.pool, p))
                .map(|p| p.str("title").to_string()),
            blocked: c
                .pool
                .by_index(ModelKind::IssueRelation, "related_issue_id", id)
                .filter(|rel| rel.int("kind") == 0)
                .filter_map(|rel| rel.id_field("issue_id"))
                .filter_map(|b| live_issue(&c.pool, b))
                .any(|b| {
                    b.id_field("state_id")
                        .and_then(|s| l.states.get(&s))
                        .is_some_and(|s| s.kind < STATE_DONE)
                }),
            created: r.int("created_at") / 86_400_000,
            updated: l.activity.of(r).updated_at / 86_400_000,
            state_since: l.activity.of(r).state_since,
        })
    }
}

/// Status colour of a group header for state kind `kind`.
pub(crate) fn header_color(kind: i64, t: &Theme) -> Hsla {
    t.status_color(kind)
}
