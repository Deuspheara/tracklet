//! Cross-row rules of a write: what may change, and what a row may point at.
//!
//! A child row's visibility comes from its own `team_id`, so that team must be the one of the
//! issue it hangs off, and every link must stay inside what the writer is allowed to see:
//! otherwise a client could plant rows in a group it does not belong to, or reach into one.
//! A workspace always keeps an owner: a write that would demote or remove the last one is
//! refused (TRK-196). Two labels cannot take the same name (TRK-468).
//! Owns: `never_changes`, `workspace_owner`, `Work::check_refs`, `Work::keep_an_owner`. Entry
//! points: called by `insert`, `update` and after a transaction's operations.
//! Not allowed: writing rows. Role checks live in `authz`.
use super::{Reject, Work, rej};
use model::*;
use std::collections::HashMap;
use uuid::Uuid;

/// Whether `field` of a `kind` row is fixed at insert time.
pub(super) fn never_changes(kind: ModelKind, field: &str) -> bool {
    use ModelKind as K;
    matches!(
        field,
        "id" | "number" | "creator_id" | "created_at" | "author_id" | "team_id"
    ) || match kind {
        K::Membership => field == "user_id",
        K::Comment
        | K::IssueHistory
        | K::Attachment
        | K::IssueRelation
        | K::IssueMilestone
        | K::IssueActivity
        | K::IssueTrash
        | K::IssueTriage
        | K::Reaction => field == "issue_id",
        K::GitLink => matches!(field, "issue_id" | "source_id" | "kind"),
        K::ExternalLink => matches!(field, "issue_id" | "source_id" | "kind" | "provider"),
        // Named by its issue and person (`issue_workspace_id`).
        K::IssueWorkspace | K::IssueCheckpoint => matches!(field, "issue_id" | "user_id"),
        K::IssueDescriptionVersion => field == "issue_id",
        // Server-generated: a recipient only marks it read.
        K::Notification => field != "read_at",
        // `user_id` decides who sees these rows; handing one over would plant it on someone.
        K::NotificationState => matches!(field, "user_id" | "notification_id"),
        K::Reminder => matches!(field, "user_id" | "issue_id" | "queue_id"),
        K::EmailPrefs => matches!(field, "user_id" | "queue_id"),
        K::SavedDraft => field == "user_id",
        // A person's favorite is named by whose it is and what it is.
        K::Favorite => matches!(field, "user_id" | "kind"),
        K::CycleNote | K::CycleArchive => field == "cycle_id",
        K::DocumentVersion => field == "document_id",
        K::DocumentComment => matches!(field, "document_id" | "parent_id" | "quote" | "offset"),
        K::DocumentSubscription => matches!(field, "user_id" | "document_id"),
        K::IssueSubscription => matches!(field, "user_id" | "issue_id"),
        K::View => field == "owner_id",
        // The membership id is derived from both ends.
        K::InitiativeProject => matches!(field, "initiative_id" | "project_id"),
        K::InitiativeUpdate => field == "initiative_id",
        K::ProjectPlan | K::ProjectIcon => field == "project_id",
        K::UserAvatar => field == "user_id",
        K::UserBlock => matches!(field, "user_id" | "blocked_id"),
        K::InitiativePlan => field == "initiative_id",
        K::TeamProfile => matches!(field, "parent_id" | "inherits"),
        K::ProjectDependency => matches!(field, "project_id" | "blocker_id"),
        _ => false,
    }
}

/// A membership that makes its person an owner of the workspace (not of one team).
pub(super) fn workspace_owner(row: &Row) -> bool {
    row.model == ModelKind::Membership
        && row.id_field("team_id").is_none()
        && row.int("role") >= ROLE_OWNER
}

/// Whether `row` already pointed at `id` through `field`.
fn held(row: Option<&Row>, field: &str, id: Uuid) -> bool {
    row.is_some_and(|r| r.id_field(field) == Some(id) || r.ids(field).contains(&id))
}

impl Work<'_> {
    /// After a write that touched an owner's membership: some owner must be left.
    pub(super) async fn keep_an_owner(&mut self) -> Result<(), Reject> {
        let rows = self.tx.all().await?;
        if rows.iter().any(workspace_owner) {
            Ok(())
        } else {
            rej("a workspace must keep an owner: make someone else owner first")
        }
    }

    /// Admins manage every team's settings; issues are linked to only by who can read them, as
    /// a relation changes them. Everyone else links only to rows they can read.
    fn may_link_to(&self, row: &Row) -> bool {
        self.p.system
            || (row.model != ModelKind::Issue && self.p.role.is_some_and(|r| r >= ROLE_ADMIN))
            || row.groups.iter().any(|g| self.p.groups.contains(g))
    }

    /// A team's key names its issues, so no two teams share one, seen by the actor or not.
    async fn check_team_key(&mut self, fields: &Fields, old: Option<&Row>) -> Result<(), Reject> {
        let Some(key) = fields.get("key").and_then(Value::as_str) else {
            return Ok(());
        };
        if old.is_some_and(|r| r.str("key").eq_ignore_ascii_case(key)) {
            return Ok(());
        }
        let id = fields.get("id").and_then(Value::as_id);
        let taken = self.tx.all().await?.iter().any(|t| {
            t.model == ModelKind::Team && Some(t.id) != id && t.str("key").eq_ignore_ascii_case(key)
        });
        if taken {
            rej("that key is already used")
        } else {
            Ok(())
        }
    }

    /// No two labels a writer can pick from share a name: a workspace label clashes with every
    /// label they see, a team's with the workspace's and its own. Only a new name is checked, so
    /// duplicates from before this rule can still be edited.
    async fn check_label_name(&mut self, fields: &Fields, old: Option<&Row>) -> Result<(), Reject> {
        let lower = |name: &str| name.trim().to_lowercase();
        let Some(name) = fields.get("name").and_then(Value::as_str).map(lower) else {
            return Ok(());
        };
        if old.is_some_and(|r| lower(r.str("name")) == name) {
            return Ok(());
        }
        let id = fields.get("id").and_then(Value::as_id);
        let team = fields.get("team_id").and_then(Value::as_id);
        let taken = self
            .tx
            .of_kinds(&[ModelKind::Label])
            .await?
            .iter()
            .any(|l| {
                let same_scope = match (team, l.id_field("team_id")) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                };
                Some(l.id) != id
                    && same_scope
                    && lower(l.str("name")) == name
                    && self.may_link_to(l)
            });
        if taken {
            rej("a label with that name already exists")
        } else {
            Ok(())
        }
    }

    /// The GitHub integration signs its activity with an actor that is no user.
    fn is_integration(&self, model: ModelKind, field: &str, id: Uuid) -> bool {
        self.p.system
            && model == ModelKind::IssueHistory
            && field == "actor_id"
            && is_connector_actor(self.ws, id)
    }

    /// Check the references of a row about to be written. `fields` is the whole new row, `old`
    /// and `only` (the changed fields) are set for updates, which check what changed.
    pub(super) async fn check_refs(
        &mut self,
        model: ModelKind,
        fields: &Fields,
        old: Option<&Row>,
        only: Option<&Fields>,
    ) -> Result<(), Reject> {
        // Gather every referenced row and fetch them in one round trip.
        let mut wanted: Vec<(&'static str, ModelKind, Uuid)> = vec![];
        for fm in meta(model).fields {
            let Some(rk) = fm.reference else { continue };
            if let Some(o) = only
                && !o.contains_key(fm.name)
            {
                continue;
            }
            match fields.get(fm.name) {
                Some(Value::Id(i)) if !self.is_integration(model, fm.name, *i) => {
                    wanted.push((fm.name, rk, *i))
                }
                Some(Value::Ids(v)) => wanted.extend(v.iter().map(|i| (fm.name, rk, *i))),
                _ => {}
            }
        }
        let mut keys: Vec<(ModelKind, Uuid)> = wanted.iter().map(|w| (w.1, w.2)).collect();
        keys.sort();
        keys.dedup();
        let rows = self.tx.get_many(&keys).await?;
        let found: HashMap<(ModelKind, Uuid), &Row> =
            rows.iter().map(|r| ((r.model, r.id), r)).collect();
        for (field, rk, id) in &wanted {
            let hidden = |r: &Row| {
                matches!(
                    rk,
                    ModelKind::Issue
                        | ModelKind::Label
                        | ModelKind::WorkflowState
                        | ModelKind::Cycle
                ) && !held(old, field, *id)
                    && !self.may_link_to(r)
            };
            // One answer for "missing" and "not yours to see": no probing for other teams' ids.
            if found.get(&(*rk, *id)).is_none_or(|r| hidden(r)) {
                return rej(format!("`{field}` references a missing {}", rk.name()));
            }
        }
        let id_of = |field: &str| fields.get(field).and_then(Value::as_id);
        let team = id_of("team_id");
        let of = |kind, field: &str| found.get(&(kind, id_of(field)?)).copied();
        match model {
            ModelKind::Team if !self.p.system => self.check_team_key(fields, old).await?,
            ModelKind::Label if !self.p.system => self.check_label_name(fields, old).await?,
            ModelKind::Comment
            | ModelKind::Attachment
            | ModelKind::IssueRelation
            | ModelKind::IssueMilestone
            | ModelKind::Reaction
            | ModelKind::GitLink
            | ModelKind::ExternalLink
            | ModelKind::IssueWorkspace
            | ModelKind::IssueCheckpoint
            | ModelKind::IssueDescriptionVersion
            | ModelKind::IssueActivity
            | ModelKind::IssueTrash
            | ModelKind::IssueTriage
            | ModelKind::IssueHistory => {
                if let Some(issue) = of(ModelKind::Issue, "issue_id")
                    && issue.id_field("team_id") != team
                {
                    return rej(format!("{} team differs from the issue team", model.name()));
                }
                let comment_field = match model {
                    ModelKind::Comment => "parent_id",
                    _ => "comment_id",
                };
                if let Some(comment) = of(ModelKind::Comment, comment_field)
                    && comment.id_field("issue_id") != id_of("issue_id")
                {
                    return rej("comment belongs to a different issue");
                }
            }
            ModelKind::Issue => {
                if let Some(st) = of(ModelKind::WorkflowState, "state_id")
                    && st.id_field("team_id") != team
                {
                    return rej("state belongs to a different team");
                }
                if let Some(cycle) = of(ModelKind::Cycle, "cycle_id")
                    && cycle.id_field("team_id") != team
                {
                    return rej("cycle belongs to a different team");
                }
                for (field, rk, id) in &wanted {
                    if *rk == ModelKind::Label
                        && !held(old, field, *id)
                        && found
                            .get(&(*rk, *id))
                            .and_then(|l| l.id_field("team_id"))
                            .is_some_and(|t| Some(t) != team)
                    {
                        return rej("label belongs to a different team");
                    }
                }
                if let Some(u) = of(ModelKind::User, "delegate_agent_id")
                    && u.int("kind") != USER_AGENT
                {
                    return rej("delegate must be an agent user");
                }
            }
            ModelKind::Reminder if old.is_none() => {
                if id_of("queue_id") != Some(self.ws) {
                    return rej("a reminder belongs to its workspace");
                }
                let (user, issue) = (id_of("user_id"), id_of("issue_id"));
                if user.zip(issue).map(|(u, i)| reminder_id(u, i)) != id_of("id") {
                    return rej("reminder id must derive from its user and issue");
                }
            }
            ModelKind::InitiativePlan => {
                let moved = only.is_none_or(|o| o.contains_key("parent_id"));
                if let (true, Some(me), Some(parent)) =
                    (moved, id_of("initiative_id"), id_of("parent_id"))
                {
                    self.check_nesting(me, parent).await?;
                }
            }
            ModelKind::TeamProfile if old.is_none() => {
                let int = |f: &str| fields.get(f).and_then(Value::as_int).unwrap_or(0);
                if let Some(team) = team {
                    if id_of("id") != Some(team_profile_id(team)) {
                        return rej("the id of a team's profile derives from the team");
                    }
                    self.check_sub_team(team, id_of("parent_id"), int("inherits"))
                        .await?;
                }
            }
            ModelKind::CycleAutoAdd if old.is_none() => {
                if team.map(cycle_auto_add_id) != id_of("id") {
                    return rej("the id of a team's cycle setting derives from the team");
                }
            }
            ModelKind::CycleArchive => {
                if let Some(cycle) = of(ModelKind::Cycle, "cycle_id")
                    && cycle.id_field("team_id") != team
                {
                    return rej("archive team differs from the cycle team");
                }
                if old.is_none() && id_of("cycle_id").map(cycle_archive_id) != id_of("id") {
                    return rej("the id of a cycle's archive derives from the cycle");
                }
            }
            ModelKind::CycleNote => {
                if let Some(cycle) = of(ModelKind::Cycle, "cycle_id")
                    && cycle.id_field("team_id") != team
                {
                    return rej("note team differs from the cycle team");
                }
                if old.is_none() && id_of("cycle_id").map(cycle_note_id) != id_of("id") {
                    return rej("the id of a cycle's note derives from the cycle");
                }
            }
            ModelKind::Document => {
                if let Some(issue) = of(ModelKind::Issue, "issue_id")
                    && issue.id_field("team_id") != team
                {
                    return rej("a document of an issue belongs to its team");
                }
            }
            ModelKind::DocumentComment => {
                if let Some(document) = of(ModelKind::Document, "document_id")
                    && document.id_field("team_id") != team
                {
                    return rej("comment team differs from the document team");
                }
                if let Some(parent) = of(ModelKind::DocumentComment, "parent_id")
                    && parent.id_field("document_id") != id_of("document_id")
                {
                    return rej("comment belongs to a different document");
                }
            }
            ModelKind::IssueSubscription if old.is_none() => {
                let derived = id_of("user_id")
                    .zip(id_of("issue_id"))
                    .map(|(u, i)| issue_subscription_id(u, i));
                if derived != id_of("id") {
                    return rej("subscription id must derive from its user and issue");
                }
            }
            ModelKind::UserBlock if old.is_none() => {
                let derived = id_of("user_id")
                    .zip(id_of("blocked_id"))
                    .map(|(u, b)| user_block_id(u, b));
                if derived != id_of("id") {
                    return rej("block id must derive from its two people");
                }
                let blocked = of(ModelKind::User, "blocked_id");
                if blocked.is_some_and(|u| u.int("kind") == USER_AGENT) {
                    return rej("agents cannot be blocked");
                }
            }
            ModelKind::DocumentSubscription if old.is_none() => {
                let derived = id_of("user_id")
                    .zip(id_of("document_id"))
                    .map(|(u, d)| document_subscription_id(u, d));
                if derived != id_of("id") {
                    return rej("subscription id must derive from its user and document");
                }
            }
            ModelKind::Favorite => {
                let kind = fields.get("kind").and_then(Value::as_int);
                let Some(kind) = kind.filter(|k| (FAVORITE_VIEW..=FAVORITE_BAR).contains(k)) else {
                    return rej("unknown kind of favorite");
                };
                // Also on a change: only the bar's row may be pointed elsewhere.
                let derived = id_of("user_id")
                    .zip(id_of("target_id"))
                    .map(|(user, target)| favorite_row_id(user, kind, target));
                if derived != id_of("id") {
                    return rej("the id of a favorite derives from its user and what it names");
                }
            }
            ModelKind::EmailPrefs if old.is_none() => {
                if id_of("queue_id") != Some(self.ws) {
                    return rej("mail preferences belong to their workspace");
                }
                if id_of("user_id").map(email_prefs_id) != id_of("id") {
                    return rej("mail preferences id must derive from its user");
                }
            }
            ModelKind::NotificationState if old.is_none() && !self.p.system => {
                // The id is derived from the notification, so a foreign row would squat the
                // recipient's triage state.
                let Some(target) = id_of("notification_id") else {
                    return rej("unknown notification");
                };
                if id_of("id") != Some(notification_state_id(target)) {
                    return rej("notification state id must derive from its notification");
                }
                let n = self.tx.get(ModelKind::Notification, target).await?;
                if n.is_none_or(|n| n.id_field("user_id") != id_of("user_id")) {
                    return rej("unknown notification");
                }
            }
            _ => {}
        }
        Ok(())
    }
    /// Putting `me` under `parent` must not make a loop, nor nest deeper than allowed.
    async fn check_nesting(&mut self, me: Uuid, parent: Uuid) -> Result<(), Reject> {
        // The chain above, `parent` included.
        let (mut at, mut above) = (Some(parent), 0);
        while let Some(i) = at {
            if i == me {
                return rej("an initiative cannot be under one of its own sub-initiatives");
            }
            above += 1;
            if above >= MAX_INITIATIVE_DEPTH {
                break;
            }
            let plan = self
                .tx
                .get(ModelKind::InitiativePlan, initiative_plan_id(i))
                .await?;
            at = plan.and_then(|p| p.id_field("parent_id"));
        }
        // The levels below, `me` included.
        let (mut level, mut below) = (vec![me], 0);
        while !level.is_empty() && below <= MAX_INITIATIVE_DEPTH {
            below += 1;
            let mut next = vec![];
            for i in level {
                let children = self
                    .tx
                    .find(ModelKind::InitiativePlan, "parent_id", i)
                    .await?;
                next.extend(children.iter().filter_map(|c| c.id_field("initiative_id")));
            }
            level = next;
        }
        if above + below > MAX_INITIATIVE_DEPTH {
            return rej(format!(
                "initiatives nest at most {MAX_INITIATIVE_DEPTH} levels deep"
            ));
        }
        Ok(())
    }
}
