//! Maintenance: repair rows that break the cross-row rules of `integrity.rs`. Such rows were
//! written before the server enforced the rules; no write today produces them.
//!
//! The whole workspace is checked under its write lock. Fixes are written like any other change,
//! as sync actions in one storage transaction, so clients converge; a second run finds nothing.
//! A row that moves to another audience is deleted for the old one and inserted for the new one.
//! Owns: `Engine::repair_integrity`, `RepairReport`, `Finding`. Entry points: the server's
//! `--repair-integrity` command.
//! Not allowed: editing rich text, or touching workspaces, teams, users and memberships.
use super::{Engine, EngineError};
use crate::authz;
use model::*;
use protocol::{Action, SyncAction};
use std::collections::BTreeMap;
use uuid::Uuid;

/// The one finding current data can show: access lost after the notification was written.
pub const UNREADABLE_NOTIFICATION: &str = "announces an issue its recipient cannot read";

type Key = (ModelKind, Uuid);
type Rows = BTreeMap<Key, Row>;

/// One broken rule on one row, and what the repair does about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub model: ModelKind,
    pub id: Uuid,
    pub problem: &'static str,
    pub fix: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct RepairReport {
    /// Repaired (or, in a dry run, to be repaired).
    pub findings: Vec<Finding>,
    /// Broken, but with no safe automatic fix: left as they are.
    pub unfixable: Vec<Finding>,
    /// Sync actions written (0 in a dry run).
    pub written: usize,
}

enum Fix {
    Delete,
    Set(&'static str, Value),
}

const DELETE: &str = "delete the row";

struct Check<'a> {
    ws: Uuid,
    rows: &'a Rows,
}

impl Check<'_> {
    fn get(&self, model: ModelKind, id: Option<Uuid>) -> Option<&Row> {
        self.rows.get(&(model, id?))
    }

    /// Groups and workspace role of `user`.
    fn access(&self, user: Uuid) -> (Vec<Uuid>, Option<i64>) {
        let memberships: Vec<Row> = self
            .rows
            .range((ModelKind::Membership, Uuid::nil())..=(ModelKind::Membership, Uuid::max()))
            .map(|(_, r)| r)
            .filter(|r| r.id_field("user_id") == Some(user))
            .cloned()
            .collect();
        authz::groups_from_memberships(self.ws, user, &memberships)
    }

    /// Rules of a row hanging off an issue.
    fn child(&self, r: &Row) -> Option<(Fix, &'static str, &'static str)> {
        let Some(issue) = self.get(ModelKind::Issue, r.id_field("issue_id")) else {
            return Some((Fix::Delete, "its issue does not exist", DELETE));
        };
        let team = issue.id_field("team_id");
        if r.id_field("team_id") != team {
            let author = match r.model {
                ModelKind::Comment => r.id_field("author_id"),
                ModelKind::Attachment => r.id_field("creator_id"),
                ModelKind::Reaction => r.id_field("user_id"),
                _ => None,
            };
            if let Some(author) = author {
                let (groups, role) = self.access(author);
                let reads = role.is_some_and(|x| x >= ROLE_ADMIN)
                    || issue.groups.iter().any(|g| groups.contains(g));
                if !reads {
                    return Some((
                        Fix::Delete,
                        "written into another team by someone who cannot read the issue",
                        DELETE,
                    ));
                }
            }
            return Some((
                Fix::Set("team_id", team.map_or(Value::Null, Value::Id)),
                "not in the team of its issue",
                "move it to the issue's team",
            ));
        }
        let elsewhere = |comment: Uuid| {
            self.get(ModelKind::Comment, Some(comment))
                .is_none_or(|c| c.id_field("issue_id") != r.id_field("issue_id"))
        };
        match r.model {
            ModelKind::Comment if r.id_field("parent_id").is_some_and(elsewhere) => Some((
                Fix::Set("parent_id", Value::Null),
                "replies to a comment that is not on its issue",
                "make it a top-level comment",
            )),
            ModelKind::Reaction if r.id_field("comment_id").is_some_and(elsewhere) => Some((
                Fix::Delete,
                "reacts to a comment that is not on its issue",
                DELETE,
            )),
            ModelKind::IssueRelation
                if self
                    .get(ModelKind::Issue, r.id_field("related_issue_id"))
                    .is_none() =>
            {
                Some((Fix::Delete, "relates to a missing issue", DELETE))
            }
            _ => None,
        }
    }

    /// Rules of an issue's own links. `Err` carries a problem with no fix.
    fn issue(&self, r: &Row) -> Result<Option<(Fix, &'static str, &'static str)>, &'static str> {
        let team = r.id_field("team_id");
        let foreign = |row: Option<&Row>| row.is_none_or(|x| x.id_field("team_id") != team);
        let state = self.get(ModelKind::WorkflowState, r.id_field("state_id"));
        if foreign(state) {
            // Same kind of status in the issue's own team, else its first one.
            let kind = state.map(|s| s.int("kind"));
            let replacement = self
                .rows
                .values()
                .filter(|s| s.model == ModelKind::WorkflowState && s.id_field("team_id") == team)
                .min_by_key(|s| (Some(s.int("kind")) != kind, s.str("position"), s.id));
            let Some(to) = replacement else {
                return Err("its status is not one of its team, which has none");
            };
            return Ok(Some((
                Fix::Set("state_id", Value::Id(to.id)),
                "its status belongs to a different team",
                "use the team's matching status",
            )));
        }
        let cycle = r.id_field("cycle_id");
        if cycle.is_some() && foreign(self.get(ModelKind::Cycle, cycle)) {
            return Ok(Some((
                Fix::Set("cycle_id", Value::Null),
                "its cycle belongs to a different team",
                "remove it from the cycle",
            )));
        }
        let labels = r.ids("label_ids");
        let kept: Vec<Uuid> = labels
            .iter()
            .copied()
            .filter(|l| {
                self.get(ModelKind::Label, Some(*l))
                    .is_some_and(|l| l.id_field("team_id").is_none_or(|t| Some(t) == team))
            })
            .collect();
        if kept.len() != labels.len() {
            return Ok(Some((
                Fix::Set("label_ids", Value::Ids(kept)),
                "carries a label of a different team",
                "remove the label",
            )));
        }
        let delegate = r.id_field("delegate_agent_id");
        if delegate.is_some()
            && self
                .get(ModelKind::User, delegate)
                .is_none_or(|u| u.int("kind") != USER_AGENT)
        {
            return Ok(Some((
                Fix::Set("delegate_agent_id", Value::Null),
                "delegated to something that is not an agent",
                "remove the delegate",
            )));
        }
        Ok(None)
    }

    /// Inbox rows: only about issues their recipient reads, triage only of their own.
    fn inbox(&self, r: &Row) -> Option<(Fix, &'static str, &'static str)> {
        let user = r.id_field("user_id")?;
        match r.model {
            ModelKind::Notification => {
                let issue = self.get(ModelKind::Issue, r.id_field("issue_id"))?;
                let (groups, role) = self.access(user);
                let reads = role.is_some() && issue.groups.iter().any(|g| groups.contains(g));
                (!reads).then_some((Fix::Delete, UNREADABLE_NOTIFICATION, DELETE))
            }
            ModelKind::NotificationState => {
                let target = r.id_field("notification_id");
                let own = target.is_some_and(|t| notification_state_id(t) == r.id)
                    && self
                        .get(ModelKind::Notification, target)
                        .is_some_and(|n| n.id_field("user_id") == Some(user));
                (!own).then_some((
                    Fix::Delete,
                    "is not the triage state of its user's notification",
                    DELETE,
                ))
            }
            _ => None,
        }
    }

    /// A link that deleting its target should have cleared. Only indexed links are cleared on
    /// delete; the others (authors, a notification's issue) outlive their target on purpose.
    fn dangling(&self, r: &Row) -> Option<(Fix, &'static str, &'static str)> {
        for f in meta(r.model).fields.iter().filter(|f| f.indexed) {
            let Some(kind) = f.reference else { continue };
            let missing = |id: &Uuid| self.get(kind, Some(*id)).is_none();
            let cleared = match (f.ty, r.get(f.name)) {
                (FieldType::OptId, Some(Value::Id(i))) if missing(i) => Value::Null,
                (FieldType::Ids, Some(Value::Ids(v))) if v.iter().any(missing) => {
                    Value::Ids(v.iter().copied().filter(|i| !missing(i)).collect())
                }
                _ => continue,
            };
            return Some((
                Fix::Set(f.name, cleared),
                "links to a row that does not exist",
                "clear the link",
            ));
        }
        None
    }

    fn row(&self, r: &Row) -> Result<Option<(Fix, &'static str, &'static str)>, &'static str> {
        use ModelKind as K;
        let found = match r.model {
            K::Workspace | K::Team | K::User | K::Membership => return Ok(None),
            K::Comment
            | K::Attachment
            | K::IssueRelation
            | K::IssueMilestone
            | K::Reaction
            | K::GitLink
            | K::ExternalLink
            | K::IssueWorkspace
            | K::IssueCheckpoint
            | K::IssueDescriptionVersion
            | K::IssueActivity
            | K::IssueTrash
            | K::IssueTriage
            | K::IssueHistory => self.child(r),
            K::Issue => self.issue(r)?,
            K::Notification | K::NotificationState => self.inbox(r),
            _ => None,
        };
        Ok(found.or_else(|| self.dangling(r)).or_else(|| {
            (r.groups != groups_for(r.model, self.ws, r.id, &r.fields)).then_some((
                // Any field: writing it recomputes the groups.
                Fix::Set("id", Value::Id(r.id)),
                "visible to the wrong people",
                "give it to the right audience",
            ))
        }))
    }
}

/// Apply every fix to `rows` until all rules hold (a deleted comment takes its reactions along).
fn plan(ws: Uuid, rows: &mut Rows) -> RepairReport {
    let mut report = RepairReport::default();
    loop {
        let mut changed = false;
        report.unfixable.clear();
        let keys: Vec<Key> = rows.keys().copied().collect();
        for key in keys {
            let Some(row) = rows.get(&key) else { continue };
            let (model, id) = key;
            let finding = |problem, fix| Finding {
                model,
                id,
                problem,
                fix,
            };
            match (Check { ws, rows }).row(row) {
                Ok(None) => {}
                Err(problem) => report.unfixable.push(finding(problem, "")),
                Ok(Some((fix, problem, what))) => {
                    report.findings.push(finding(problem, what));
                    changed = true;
                    match fix {
                        Fix::Delete => {
                            rows.remove(&key);
                        }
                        Fix::Set(field, value) => {
                            let r = rows.get_mut(&key).expect("present");
                            r.fields.insert(field.into(), value);
                            r.groups = groups_for(model, ws, id, &r.fields);
                        }
                    }
                }
            }
        }
        if !changed {
            return report;
        }
    }
}

impl Engine {
    /// Check every row of `ws`; with `apply`, repair what breaks a rule and tell the clients.
    pub async fn repair_integrity(
        &self,
        ws: Uuid,
        apply: bool,
    ) -> Result<RepairReport, EngineError> {
        let mut st = self.store.begin(ws).await?;
        let last = st.lock().await?;
        let before: Rows = st
            .all()
            .await?
            .into_iter()
            .map(|r| ((r.model, r.id), r))
            .collect();
        let mut after = before.clone();
        let mut report = plan(ws, &mut after);
        if !apply || report.findings.is_empty() {
            return Ok(report); // dropping the transaction writes nothing
        }
        let (tx_id, ts) = (Uuid::now_v7(), self.clock.now_ms());
        let mut actions: Vec<SyncAction> = vec![];
        let mut draft = |r: &Row, action, data: Fields, groups: Vec<Uuid>| {
            actions.push(SyncAction {
                sync_id: last + 1 + actions.len() as i64,
                model: r.model,
                model_id: r.id,
                action,
                data,
                groups,
                row_groups: vec![],
                tx_id,
                actor_id: Uuid::nil(),
                ts,
            });
        };
        for (key, old) in &before {
            match after.get(key) {
                None => {
                    st.remove(old.model, old.id).await?;
                    draft(old, Action::Delete, Fields::new(), old.groups.clone());
                }
                Some(new) if new != old => {
                    st.put(new.clone()).await?;
                    if new.groups == old.groups {
                        let diff = new
                            .fields
                            .iter()
                            .filter(|(k, v)| old.fields.get(*k) != Some(v))
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect();
                        draft(new, Action::Update, diff, new.groups.clone());
                    } else {
                        draft(old, Action::Delete, Fields::new(), old.groups.clone());
                        draft(new, Action::Insert, new.fields.clone(), new.groups.clone());
                    }
                }
                Some(_) => {}
            }
        }
        report.written = actions.len();
        st.append(actions.clone()).await?;
        st.commit().await?;
        self.announce(ws, last, &actions).await;
        Ok(report)
    }
}
