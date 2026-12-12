//! Who hears of a change, and the notification rows.
//!
//! Owns: `notify`, `notify_mentions`, `audience`, `can_notify`, `insert_notification`.
//! Must not: notify someone about an issue they cannot read, or someone who blocked the actor.
use super::*;

impl Work<'_> {
    /// `@user` mentions that a commit introduced notify the mentioned user (not the author).
    pub(super) async fn notify_mentions(
        &mut self,
        mentioned: &[richtext::Mention],
        issue: Option<Uuid>,
    ) -> Result<(), Reject> {
        for m in mentioned {
            if m.kind == richtext::MentionKind::User && m.id != self.p.user_id {
                self.notify(m.id, NOTIF_MENTIONED, issue).await?;
            }
        }
        Ok(())
    }

    pub(super) async fn notify(
        &mut self,
        user: Uuid,
        kind: i64,
        issue: Option<Uuid>,
    ) -> Result<(), Reject> {
        // System operations (seeding, invitations) never notify, except what the GitHub
        // integration and the automations do; neither does self-assignment.
        let quiet = self.p.system
            && !is_connector_actor(self.ws, self.p.user_id)
            && self.p.user_id != automation_actor_id(self.ws);
        if quiet || user == self.p.user_id || user.is_nil() {
            return Ok(());
        }
        let id = self.derived_id();
        if !self.can_notify(user, issue).await? {
            return Ok(());
        }
        self.insert_notification(id, user, kind, issue).await
    }

    /// Who hears of a comment on `issue` or a change of its status (TRK-194): its assignee and
    /// creator, and whoever subscribed to it, less whoever muted it. Assignments and mentions
    /// address someone directly and do not ask this.
    pub(super) async fn audience(&mut self, issue: &Row) -> Result<Vec<Uuid>, Reject> {
        let mut who: Vec<Uuid> = [issue.id_field("assignee_id"), issue.id_field("creator_id")]
            .into_iter()
            .flatten()
            .collect();
        let chosen = self
            .tx
            .find(ModelKind::IssueSubscription, "issue_id", issue.id)
            .await?;
        let (mut subscribed, mut muted) = (Vec::new(), Vec::new());
        for row in &chosen {
            let Some(user) = row.id_field("user_id") else {
                continue;
            };
            if row.fields.get("subscribed") == Some(&Value::Bool(true)) {
                subscribed.push(user);
            } else {
                muted.push(user);
            }
        }
        // In a stable order, so derived notification ids do not depend on the store.
        subscribed.sort_unstable();
        who.extend(subscribed);
        let mut seen = std::collections::HashSet::new();
        who.retain(|u| !muted.contains(u) && seen.insert(*u));
        Ok(who)
    }

    /// Only notify real members of this workspace, and only about issues they can read: a
    /// mention, assignment or reaction must not announce another team's work.
    pub(super) async fn can_notify(
        &mut self,
        user: Uuid,
        issue: Option<Uuid>,
    ) -> Result<bool, Reject> {
        if self.tx.get(ModelKind::User, user).await?.is_none() {
            return Ok(false);
        }
        let ms = self.tx.find(ModelKind::Membership, "user_id", user).await?;
        let (groups, role) = authz::groups_from_memberships(self.ws, user, &ms);
        if role.is_none() {
            return Ok(false);
        }
        let Some(i) = issue else { return Ok(true) };
        let row = self.tx.get(ModelKind::Issue, i).await?;
        Ok(row.is_some_and(|r| r.groups.iter().any(|g| groups.contains(g))))
    }

    /// Whether `user` blocked the actor of this transaction: they then hear nothing from them.
    pub(super) async fn blocked_the_actor(&mut self, user: Uuid) -> Result<bool, Reject> {
        let id = user_block_id(user, self.p.user_id);
        Ok(self.tx.get(ModelKind::UserBlock, id).await?.is_some())
    }

    /// Write notification `id` for `user`, caused by the actor of this transaction.
    pub(super) async fn insert_notification(
        &mut self,
        id: Uuid,
        user: Uuid,
        kind: i64,
        issue: Option<Uuid>,
    ) -> Result<(), Reject> {
        if self.blocked_the_actor(user).await? {
            return Ok(());
        }
        let mut f = Fields::new();
        f.insert("id".into(), Value::Id(id));
        f.insert("user_id".into(), Value::Id(user));
        f.insert("kind".into(), Value::Int(kind));
        f.insert("issue_id".into(), issue.map_or(Value::Null, Value::Id));
        f.insert("actor_id".into(), Value::Id(self.p.user_id));
        f.insert("read_at".into(), Value::Null);
        f.insert("created_at".into(), Value::Int(self.ts));
        let mut row = Row::new(ModelKind::Notification, id, f.clone());
        row.groups = vec![user];
        self.tx.put(row).await?;
        self.draft(
            ModelKind::Notification,
            id,
            Action::Insert,
            f,
            vec![user],
            vec![],
        );
        Ok(())
    }
}
