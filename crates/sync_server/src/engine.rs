//! The mutation pipeline.
//!
//! authenticate → idempotency (tx_id) → validate → authorize → write rows →
//! allocate sync_ids → append sync_actions → record tx_id → COMMIT → publish.
//!
//! Everything before COMMIT happens in one storage transaction holding the per-workspace
//! lock, so ids are handed out in commit order and never skip. Publishing is best-effort:
//! gap repair (see `session`) guarantees delivery even if the bus loses the message.
mod activity;
mod adopt;
mod automations;
mod cycle_add;
mod descriptions;
mod documents;
mod duplicates;
mod inherit;
mod integrity;
mod moves;
mod reactions;
mod recurring;
mod reindex;
mod reminders;
mod repair;
mod restore;
mod templates;
mod triage;

use crate::authz::{self, Denied, Kind, Principal, Scopes};
use crate::store::*;
pub use adopt::{AdoptReport, Adoption};
pub use automations::AutomationReport;
use bus::Bus;
use integrity::never_changes;
use model::*;
use protocol::*;
pub use repair::{Finding, RepairReport, UNREADABLE_NOTIFICATION};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use tracing::Instrument;
use uuid::Uuid;

pub trait Clock: Send + Sync + 'static {
    fn now_ms(&self) -> i64;
}
pub struct SystemClock;
impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}
/// Deterministic clock for simulation: advances by 1 ms per read.
#[derive(Default)]
pub struct ManualClock(pub AtomicI64);
impl Clock for ManualClock {
    fn now_ms(&self) -> i64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

#[derive(Clone, Debug)]
pub struct AuthCtx {
    pub user_id: Uuid,
    pub workspace_id: Uuid,
    pub scopes: Scopes,
    pub system: bool,
    /// The API token (`api_tokens.id`) the change is sent with, when it is a key's or an app's
    /// rather than the person's own session: the server records it as the change's origin.
    pub token: Option<Uuid>,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("{0}")]
    BadRequest(String),
    #[error(transparent)]
    Denied(#[from] Denied),
}

pub const SUBJECT_PREFIX: &str = "ws";

/// Upper bound on client transactions applied in one storage transaction.
pub const MAX_BATCH: usize = 64;

#[derive(Clone)]
pub struct Engine {
    pub store: Arc<dyn Store>,
    pub bus: Arc<dyn Bus>,
    pub clock: Arc<dyn Clock>,
    pub codec: Codec,
    /// Largest group commit (1 disables batching; for benchmarks).
    pub max_batch: usize,
    queues: Arc<parking_lot::Mutex<HashMap<Uuid, WsQueue>>>,
}

/// A row a transaction expects to find as it was read: `fields` as they were, or `None` for a
/// row that did not exist.
#[derive(Clone, Debug)]
pub struct Expect {
    pub model: ModelKind,
    pub id: Uuid,
    pub fields: Option<Fields>,
}

/// The refusal of a transaction whose expectation no longer holds.
pub const CHANGED_SINCE: &str = "changed since it was read";

struct Job {
    ctx: AuthCtx,
    tx: Transaction,
    expect: Vec<Expect>,
    started: std::time::Instant,
    reply: tokio::sync::oneshot::Sender<Result<ServerMsg, EngineError>>,
}

#[derive(Default)]
struct WsQueue {
    jobs: VecDeque<Job>,
    /// A leader is draining this queue.
    running: bool,
}

/// Result of [`Engine::submit`].
pub enum Pending {
    Ready(Option<Result<ServerMsg, EngineError>>),
    Queued {
        rx: tokio::sync::oneshot::Receiver<Result<ServerMsg, EngineError>>,
        inline: Option<(Engine, Uuid)>,
    },
}

impl Pending {
    pub async fn wait(self) -> Result<ServerMsg, EngineError> {
        match self {
            Pending::Ready(r) => r.expect("polled once"),
            Pending::Queued { mut rx, inline } => {
                if let Some((e, ws)) = inline {
                    e.lead(ws).await;
                }
                (&mut rx)
                    .await
                    .unwrap_or_else(|_| Err(StoreError::Other("mutation aborted".into()).into()))
            }
        }
    }
}

/// Why a transaction was refused (becomes a `Nack`).
#[derive(Debug)]
enum Reject {
    Msg(String),
    Store(StoreError),
}
impl From<StoreError> for Reject {
    fn from(e: StoreError) -> Self {
        Reject::Store(e)
    }
}
impl From<Denied> for Reject {
    fn from(e: Denied) -> Self {
        Reject::Msg(e.to_string())
    }
}
impl From<ValidationError> for Reject {
    fn from(e: ValidationError) -> Self {
        Reject::Msg(e.to_string())
    }
}
fn rej<T>(s: impl Into<String>) -> Result<T, Reject> {
    Err(Reject::Msg(s.into()))
}

const HISTORY_FIELDS: &[&str] = &[
    "title",
    "state_id",
    "priority",
    "assignee_id",
    "delegate_agent_id",
    "label_ids",
    "estimate",
    "due_date",
    "parent_id",
    "project_id",
    "cycle_id",
];
pub const NOTIF_ASSIGNED: i64 = 0;
pub const NOTIF_MENTIONED: i64 = 1;
pub const NOTIF_STATUS: i64 = 2;
pub const NOTIF_COMMENT: i64 = 3;

struct Work<'a> {
    tx: &'a mut dyn StoreTx,
    ws: Uuid,
    p: &'a Principal,
    ts: i64,
    tx_id: Uuid,
    drafts: Vec<SyncAction>,
    derived: u32,
    touched: BTreeMap<Uuid, Vec<Uuid>>,
    moves: moves::Moves,
}

fn history_text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Null => None,
        Value::Bool(b) => Some(b.to_string()),
        Value::Int(i) => Some(i.to_string()),
        Value::Str(s) => Some(s.clone()),
        Value::Id(i) => Some(i.to_string()),
        Value::Ids(v) => Some(
            v.iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(","),
        ),
        Value::Bytes(_) => None,
    }
}

impl Work<'_> {
    fn draft(
        &mut self,
        model: ModelKind,
        id: Uuid,
        action: Action,
        data: Fields,
        groups: Vec<Uuid>,
        row_groups: Vec<Uuid>,
    ) {
        self.drafts.push(SyncAction {
            sync_id: 0,
            model,
            model_id: id,
            action,
            data,
            groups,
            row_groups,
            tx_id: self.tx_id,
            actor_id: self.p.user_id,
            ts: self.ts,
        });
    }

    fn derived_id(&mut self) -> Uuid {
        self.derived += 1;
        Uuid::new_v5(
            &NS,
            &[
                self.tx_id.as_bytes().as_slice(),
                &self.derived.to_le_bytes(),
            ]
            .concat(),
        )
    }

    async fn touch_user(&mut self, user: Uuid) -> Result<(), Reject> {
        if self.touched.contains_key(&user) {
            return Ok(());
        }
        let ms = self.tx.find(ModelKind::Membership, "user_id", user).await?;
        let (g, _) = authz::groups_from_memberships(self.ws, user, &ms);
        self.touched.insert(user, g);
        Ok(())
    }

    /// `@user` mentions that a commit introduced notify the mentioned user (not the author).
    async fn notify_mentions(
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

    async fn notify(&mut self, user: Uuid, kind: i64, issue: Option<Uuid>) -> Result<(), Reject> {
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
    async fn audience(&mut self, issue: &Row) -> Result<Vec<Uuid>, Reject> {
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
    async fn can_notify(&mut self, user: Uuid, issue: Option<Uuid>) -> Result<bool, Reject> {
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
    async fn blocked_the_actor(&mut self, user: Uuid) -> Result<bool, Reject> {
        let id = user_block_id(user, self.p.user_id);
        Ok(self.tx.get(ModelKind::UserBlock, id).await?.is_some())
    }

    /// Write notification `id` for `user`, caused by the actor of this transaction.
    async fn insert_notification(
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

    async fn history(
        &mut self,
        issue: &Row,
        field: &str,
        from: Option<&Value>,
        to: Option<&Value>,
    ) -> Result<(), Reject> {
        let id = self.derived_id();
        let team = issue.id_field("team_id").unwrap_or_default();
        let mut f = Fields::new();
        f.insert("id".into(), Value::Id(id));
        f.insert("team_id".into(), Value::Id(team));
        f.insert("issue_id".into(), Value::Id(issue.id));
        f.insert("actor_id".into(), Value::Id(self.p.user_id));
        f.insert("field".into(), Value::Str(field.to_string()));
        f.insert(
            "from_value".into(),
            history_text(from).map_or(Value::Null, Value::Str),
        );
        f.insert(
            "to_value".into(),
            history_text(to).map_or(Value::Null, Value::Str),
        );
        f.insert("created_at".into(), Value::Int(self.ts));
        let mut row = Row::new(ModelKind::IssueHistory, id, f.clone());
        row.groups = vec![team];
        self.tx.put(row).await?;
        self.draft(
            ModelKind::IssueHistory,
            id,
            Action::Insert,
            f,
            vec![team],
            vec![],
        );
        Ok(())
    }

    async fn apply(&mut self, op: &Op) -> Result<(), Reject> {
        self.check_inherited(op).await?;
        match op {
            Op::Insert { model, id, fields } => self.insert(*model, *id, fields).await,
            Op::Update { model, id, fields } => self.update(*model, *id, fields).await,
            Op::LoroUpdate {
                model,
                id,
                field,
                update,
            } => self.loro(*model, *id, field, update).await,
            Op::Delete { model, id } => self.delete(*model, *id, true).await,
            Op::Archive { model, id } => self.archive(*model, *id, true).await,
            Op::Unarchive { model, id } => self.archive(*model, *id, false).await,
        }
    }

    async fn insert(&mut self, model: ModelKind, id: Uuid, fields: &Fields) -> Result<(), Reject> {
        // A reaction's id says who reacted to what with which emoji, so a second insert of it is
        // the same toggle made twice (two devices, an offline replay): accepted, changes nothing.
        // The same goes for putting a project in an initiative, and deleting an issue twice.
        let exists = self.tx.get(model, id).await?.is_some();
        let repeatable = matches!(
            model,
            ModelKind::Reaction
                | ModelKind::InitiativeProject
                | ModelKind::IssueTrash
                | ModelKind::IssueTriage
                | ModelKind::ProjectPlan
                | ModelKind::ProjectIcon
                | ModelKind::UserAvatar
                | ModelKind::UserBlock
                | ModelKind::InitiativePlan
                | ModelKind::TeamProfile
                | ModelKind::CycleArchive
                | ModelKind::ProjectDependency
                | ModelKind::DocumentSubscription
                | ModelKind::IssueSubscription
                | ModelKind::Favorite
        );
        if exists && !repeatable {
            return rej("already exists");
        }
        let mut f = fields.clone();
        f.insert("id".into(), Value::Id(id));
        // The time to purge is counted by the server's clock, not the deleting device's.
        if model == ModelKind::IssueTrash {
            f.insert("deleted_at".into(), Value::Int(self.ts));
        }
        validate_fields(model, &f, true)?;
        match model {
            // Users, teams, the workspace and its role groups share one id space for sync
            // groups, so an id that already means one of them must not become another.
            ModelKind::Team => {
                let reserved = id == self.ws
                    || (ROLE_GUEST..=ROLE_OWNER).any(|r| id == role_group(self.ws, r))
                    || self.tx.get(ModelKind::User, id).await?.is_some();
                if reserved {
                    return rej("id is reserved");
                }
            }
            ModelKind::User => {
                if self.tx.get(ModelKind::Team, id).await?.is_some() {
                    return rej("id is reserved");
                }
            }
            ModelKind::Issue => {
                let team = f.get("team_id").and_then(Value::as_id).unwrap_or_default();
                if self.tx.get(ModelKind::Team, team).await?.is_none() {
                    return rej("unknown team");
                }
                let n = self.tx.next_number(team).await?;
                f.insert("number".into(), Value::Int(n));
            }
            ModelKind::Cycle => {
                let team = f.get("team_id").and_then(Value::as_id).unwrap_or_default();
                let n = self
                    .tx
                    .next_number(Uuid::new_v5(
                        &NS,
                        [team.as_bytes().as_slice(), b"cycle"].concat().as_slice(),
                    ))
                    .await?;
                f.insert("number".into(), Value::Int(n));
            }
            _ => {}
        }
        self.check_refs(model, &f, None, None).await?;
        self.check_template(model, &f).await?;
        let issue = f.get("issue_id").and_then(Value::as_id);
        let project = f.get("project_id").and_then(Value::as_id);
        let derived = match model {
            ModelKind::ProjectPlan => project.map(project_plan_id),
            ModelKind::ProjectIcon => project.map(project_icon_id),
            ModelKind::UserAvatar => f.get("user_id").and_then(Value::as_id).map(user_avatar_id),
            ModelKind::UserBlock => {
                let of = |field: &str| f.get(field).and_then(Value::as_id);
                of("user_id")
                    .zip(of("blocked_id"))
                    .map(|(user, blocked)| user_block_id(user, blocked))
            }
            ModelKind::InitiativePlan => f
                .get("initiative_id")
                .and_then(Value::as_id)
                .map(initiative_plan_id),
            ModelKind::ProjectDependency => {
                let blocker = f.get("blocker_id").and_then(Value::as_id);
                if blocker == project {
                    return rej("a project cannot block itself");
                }
                blocker
                    .zip(project)
                    .map(|(b, p)| project_dependency_id(b, p))
            }
            ModelKind::IssueTrash => issue.map(issue_trash_id),
            ModelKind::IssueTriage => issue.map(issue_triage_id),
            _ => Some(id),
        };
        if derived != Some(id) {
            return rej(format!(
                "the id of a {} row derives from its issue",
                model.name()
            ));
        }
        let groups = groups_for(model, self.ws, id, &f);
        let mut row = Row::new(model, id, f.clone());
        row.groups = groups.clone();
        authz::can_write(self.p, Kind::Insert, model, None, Some(&row), &[], &groups)?;
        if exists {
            return Ok(());
        }
        let kept = self.kept_reactions(model, id, &f).await?;
        self.revive(model, id, &mut f, &groups).await?;
        row.fields.clone_from(&f);
        if model == ModelKind::Membership
            && let Some(u) = row.id_field("user_id")
        {
            self.touch_user(u).await?;
        }
        self.tx.put(row.clone()).await?;
        self.draft(model, id, Action::Insert, f, groups, vec![]);
        self.note_insert(&row).await?;
        self.mirror_written(&row).await?;
        self.document_row_added(&row).await?;
        self.duplicate_added(&row).await?;
        match model {
            ModelKind::Issue => {
                self.intake(&row).await?;
                self.join_current_cycle(id).await?;
                self.moves.inserted.push(row.clone());
                if let Some(a) = row.id_field("assignee_id") {
                    self.notify(a, NOTIF_ASSIGNED, Some(id)).await?;
                }
            }
            ModelKind::Reaction => self.notify_reaction(&row).await?,
            ModelKind::Comment => {
                self.restore_reactions(&row, kept).await?;
                if let Some(iid) = row.id_field("issue_id")
                    && let Some(Value::Bytes(body)) = row.fields.get("body")
                {
                    let mentioned = richtext::new_mentions(&[], body);
                    self.notify_mentions(&mentioned, Some(iid)).await?;
                }
                if let Some(iid) = row.id_field("issue_id")
                    && let Some(issue) = self.tx.get(ModelKind::Issue, iid).await?
                {
                    for u in self.audience(&issue).await? {
                        self.notify(u, NOTIF_COMMENT, Some(iid)).await?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn update(&mut self, model: ModelKind, id: Uuid, fields: &Fields) -> Result<(), Reject> {
        let Some(old) = self.tx.get(model, id).await? else {
            return Ok(());
        }; // delete wins
        validate_fields(model, fields, false)?;
        let mut diff = Fields::new();
        for (k, v) in fields {
            let fm = meta(model)
                .field(k)
                .ok_or_else(|| Reject::Msg(format!("unknown field {k}")))?;
            if fm.ty == FieldType::Loro {
                return rej("rich-text fields change through LoroUpdate");
            }
            if old.fields.get(k) != Some(v) {
                if never_changes(model, k) {
                    return rej(format!("`{k}` is immutable"));
                }
                diff.insert(k.clone(), v.clone());
            }
        }
        if diff.is_empty() {
            return Ok(());
        }
        let mut new = old.clone();
        new.fields.extend(diff.clone());
        self.check_refs(model, &new.fields, Some(&old), Some(&diff))
            .await?;
        self.check_template(model, &new.fields).await?;
        let g_old = old.groups.clone();
        let g_new = groups_for(model, self.ws, id, &new.fields);
        new.groups = g_new.clone();
        authz::can_write(
            self.p,
            Kind::Update,
            model,
            Some(&old),
            Some(&new),
            &g_old,
            &g_new,
        )?;
        if model == ModelKind::Membership
            && let Some(u) = old.id_field("user_id")
        {
            self.touch_user(u).await?;
        }
        self.tx.put(new.clone()).await?;
        if g_old == g_new {
            self.draft(model, id, Action::Update, diff.clone(), g_new, vec![]);
        } else {
            // The row changes audience (a view was shared or unshared): the old one drops it
            // without learning the new values, the new one receives the whole row.
            self.draft(model, id, Action::Delete, Fields::new(), g_old, vec![]);
            self.draft(model, id, Action::Insert, new.fields.clone(), g_new, vec![]);
        }
        self.note_update(&new, &diff).await?;
        self.mirror_written(&new).await?;
        if model == ModelKind::Document && diff.contains_key("title") {
            self.note_document(id, &[]).await?;
        }
        if model == ModelKind::Issue && diff.contains_key("state_id") {
            self.join_current_cycle(id).await?;
        }
        if model == ModelKind::Issue {
            for (k, v) in &diff {
                if HISTORY_FIELDS.contains(&k.as_str()) {
                    self.history(&new, k, old.fields.get(k), Some(v)).await?;
                }
            }
            if let Some(Value::Id(a)) = diff.get("assignee_id") {
                self.notify(*a, NOTIF_ASSIGNED, Some(id)).await?;
            }
            if diff.contains_key("state_id") {
                self.leave_triage(id).await?;
                for u in self.audience(&new).await? {
                    self.notify(u, NOTIF_STATUS, Some(id)).await?;
                }
            }
        }
        Ok(())
    }

    async fn loro(
        &mut self,
        model: ModelKind,
        id: Uuid,
        field: &str,
        update: &[u8],
    ) -> Result<(), Reject> {
        let fm = meta(model)
            .field(field)
            .ok_or_else(|| Reject::Msg(format!("unknown field {field}")))?;
        if fm.ty != FieldType::Loro {
            return rej(format!("`{field}` is not a rich-text field"));
        }
        if update.len() > MAX_RICH_BYTES {
            return rej("rich text update too large");
        }
        let Some(old) = self.tx.get(model, id).await? else {
            return self.edit_buried(model, id, field, update).await;
        };
        authz::can_write(
            self.p,
            Kind::Update,
            model,
            Some(&old),
            Some(&old),
            &old.groups,
            &old.groups,
        )?;
        let cur = match old.fields.get(field) {
            Some(Value::Bytes(b)) => b.clone(),
            _ => vec![],
        };
        let merged = richtext::merge(&cur, update);
        if merged.len() > MAX_RICH_BYTES {
            return rej("rich text too large");
        }
        let mentioned = richtext::new_mentions(&cur, &merged);
        let mut new = old.clone();
        new.fields.insert(field.to_string(), Value::Bytes(merged));
        self.tx.put(new.clone()).await?;
        if model == ModelKind::Issue && field == "description" {
            self.note_description(&new, &cur).await?;
        }
        let issue = match model {
            ModelKind::Issue => Some(id),
            ModelKind::Comment => old.id_field("issue_id"),
            _ => None,
        };
        self.notify_mentions(&mentioned, issue).await?;
        self.note_text(issue).await?;
        if model == ModelKind::Document {
            self.note_document(id, &mentioned).await?;
        }
        let mut data = Fields::new();
        data.insert(field.to_string(), Value::Bytes(update.to_vec()));
        self.draft(model, id, Action::Update, data, old.groups.clone(), vec![]);
        Ok(())
    }

    fn delete<'s>(
        &'s mut self,
        model: ModelKind,
        id: Uuid,
        top: bool,
    ) -> futures::future::BoxFuture<'s, Result<(), Reject>> {
        Box::pin(async move {
            let Some(old) = self.tx.get(model, id).await? else {
                return Ok(());
            };
            if top {
                authz::can_write(
                    self.p,
                    Kind::Delete,
                    model,
                    Some(&old),
                    None,
                    &old.groups,
                    &[],
                )?;
            }
            let mut old = old;
            self.before_delete(&mut old, top).await?;
            if model == ModelKind::Issue {
                self.return_borrowed(id).await?;
            }
            match model {
                ModelKind::Team
                    if !self
                        .tx
                        .find(ModelKind::Issue, "team_id", id)
                        .await?
                        .is_empty() =>
                {
                    return rej("team still has issues");
                }
                ModelKind::Membership => {
                    if let Some(u) = old.id_field("user_id") {
                        self.touch_user(u).await?;
                    }
                }
                _ => {}
            }
            // Cascades and detaches driven by metadata.
            for k in ModelKind::ALL {
                for fm in meta(*k)
                    .fields
                    .iter()
                    .filter(|f| f.reference == Some(model))
                {
                    let cascade = (model == ModelKind::Issue
                        && matches!(
                            *k,
                            ModelKind::Comment
                                | ModelKind::IssueHistory
                                | ModelKind::Attachment
                                | ModelKind::IssueRelation
                                | ModelKind::IssueMilestone
                                | ModelKind::Reaction
                                | ModelKind::GitLink
                                | ModelKind::ExternalLink
                                | ModelKind::IssueWorkspace
                                | ModelKind::IssueDescriptionVersion
                                | ModelKind::IssueSubscription
                                | ModelKind::IssueActivity
                                | ModelKind::IssueTrash
                                | ModelKind::IssueTriage
                                | ModelKind::Reminder
                        ))
                        || (model == ModelKind::Comment && *k == ModelKind::Reaction)
                        || (model == ModelKind::Team
                            && matches!(
                                *k,
                                ModelKind::TeamEstimate
                                    | ModelKind::IssueTemplate
                                    | ModelKind::TeamAutomation
                                    | ModelKind::TeamTriage
                                    | ModelKind::TeamDisplay
                                    | ModelKind::RecurringIssue
                                    | ModelKind::Document
                                    | ModelKind::CycleAutoAdd
                                    | ModelKind::CycleNote
                                    | ModelKind::CycleArchive
                            ))
                        // A team's own profile goes with it; one that only sat under it
                        // stands alone, keeping its copies.
                        || (model == ModelKind::Team
                            && *k == ModelKind::TeamProfile
                            && fm.name == "team_id")
                        || (model == ModelKind::Cycle
                            && matches!(*k, ModelKind::CycleNote | ModelKind::CycleArchive))
                        || (model == ModelKind::Document
                            && matches!(
                                *k,
                                ModelKind::DocumentVersion
                                    | ModelKind::DocumentComment
                                    | ModelKind::DocumentSubscription
                            ))
                        || (model == ModelKind::Project
                            && matches!(
                                *k,
                                ModelKind::Milestone
                                    | ModelKind::ProjectUpdate
                                    | ModelKind::ProjectMember
                                    | ModelKind::ProjectTeam
                                    | ModelKind::InitiativeProject
                                    | ModelKind::ProjectPlan
                                    | ModelKind::ProjectIcon
                                    | ModelKind::ProjectDependency
                            ))
                        || (model == ModelKind::Initiative
                            && matches!(
                                *k,
                                ModelKind::InitiativeProject | ModelKind::InitiativeUpdate
                            ))
                        // Its own plan goes with it; a plan that only sat under it moves to
                        // the top level.
                        || (model == ModelKind::Initiative
                            && *k == ModelKind::InitiativePlan
                            && fm.name == "initiative_id");
                    let refs = self.tx.find(*k, fm.name, id).await?;
                    for r in refs {
                        if r.model == model && r.id == id {
                            continue;
                        }
                        if cascade {
                            self.delete(*k, r.id, false).await?;
                            continue;
                        }
                        match fm.ty {
                            FieldType::OptId | FieldType::Ids => {
                                let mut f = Fields::new();
                                if fm.ty == FieldType::OptId {
                                    f.insert(fm.name.into(), Value::Null);
                                } else {
                                    f.insert(
                                        fm.name.into(),
                                        Value::Ids(
                                            r.ids(fm.name)
                                                .iter()
                                                .copied()
                                                .filter(|x| *x != id)
                                                .collect(),
                                        ),
                                    );
                                }
                                self.detach(&r, f).await?;
                            }
                            _ => {
                                if matches!(
                                    *k,
                                    ModelKind::Membership
                                        | ModelKind::Notification
                                        | ModelKind::ProjectMember
                                        | ModelKind::NotificationState
                                        | ModelKind::Reminder
                                        | ModelKind::EmailPrefs
                                        | ModelKind::DocumentSubscription
                                        | ModelKind::IssueSubscription
                                        | ModelKind::UserAvatar
                                        | ModelKind::UserBlock
                                        | ModelKind::SavedDraft
                                        | ModelKind::Favorite
                                        | ModelKind::Reaction
                                ) && model == ModelKind::User
                                {
                                    self.delete(*k, r.id, false).await?;
                                } else {
                                    return rej(format!(
                                        "{} is still referenced by {}",
                                        model.name(),
                                        k.name()
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            self.bury(&old).await?;
            self.tx.remove(model, id).await?;
            self.draft(
                model,
                id,
                Action::Delete,
                Fields::new(),
                old.groups.clone(),
                vec![],
            );
            self.note_reminder(&old).await?;
            self.mirror_removed(&old).await?;
            if top {
                self.note_delete(&old).await?;
                self.duplicate_removed(&old).await?;
            }
            self.after_delete(&old, top).await
        })
    }

    /// System-level side effect of a delete: update a referencing row (no extra authz).
    async fn detach(&mut self, r: &Row, f: Fields) -> Result<(), Reject> {
        let mut new = r.clone();
        new.fields.extend(f.clone());
        self.tx.put(new).await?;
        self.draft(r.model, r.id, Action::Update, f, r.groups.clone(), vec![]);
        Ok(())
    }

    async fn archive(&mut self, model: ModelKind, id: Uuid, archive: bool) -> Result<(), Reject> {
        if meta(model).field("archived_at").is_none() {
            return rej(format!("{} cannot be archived", model.name()));
        }
        let Some(old) = self.tx.get(model, id).await? else {
            return Ok(());
        };
        authz::can_write(
            self.p,
            Kind::Update,
            model,
            Some(&old),
            Some(&old),
            &old.groups,
            &old.groups,
        )?;
        let v = if archive {
            Value::Int(self.ts)
        } else {
            Value::Null
        };
        if old
            .fields
            .get("archived_at")
            .is_some_and(|c| c.is_null() != archive)
        {
            return Ok(()); // already in the requested state
        }
        let mut new = old.clone();
        new.fields.insert("archived_at".into(), v.clone());
        self.tx.put(new).await?;
        if model == ModelKind::Issue {
            self.touch_issue(id, false).await?;
        }
        let mut data = Fields::new();
        data.insert("archived_at".into(), v);
        self.draft(
            model,
            id,
            if archive {
                Action::Archive
            } else {
                Action::Unarchive
            },
            data,
            old.groups.clone(),
            vec![],
        );
        Ok(())
    }

    async fn finish_covering(&mut self) -> Result<(), Reject> {
        let touched = std::mem::take(&mut self.touched);
        for (user, before) in touched {
            let ms = self.tx.find(ModelKind::Membership, "user_id", user).await?;
            let (after, _) = authz::groups_from_memberships(self.ws, user, &ms);
            if after == before {
                continue;
            }
            let gained: Vec<Uuid> = after
                .iter()
                .copied()
                .filter(|g| !before.contains(g))
                .collect();
            let lost: Vec<Uuid> = before
                .iter()
                .copied()
                .filter(|g| !after.contains(g))
                .collect();
            let mut d = Fields::new();
            d.insert("user_id".into(), Value::Id(user));
            d.insert("gained".into(), Value::Ids(gained));
            d.insert("lost".into(), Value::Ids(lost));
            self.draft(
                ModelKind::Membership,
                user,
                Action::Covering,
                d,
                vec![user],
                vec![],
            );
        }
        Ok(())
    }
}

fn reply(tx_id: Uuid, r: &StoredTx) -> ServerMsg {
    if r.ok {
        ServerMsg::Ack {
            tx_id,
            sync_id: r.sync_id,
        }
    } else {
        ServerMsg::Nack {
            tx_id,
            error: r.error.clone().unwrap_or_default(),
        }
    }
}

impl Engine {
    pub fn new(store: Arc<dyn Store>, bus: Arc<dyn Bus>, clock: Arc<dyn Clock>) -> Self {
        Engine {
            store,
            bus,
            clock,
            codec: Codec::default(),
            max_batch: MAX_BATCH,
            queues: Default::default(),
        }
    }

    /// Publish what maintenance appended after `last`, in packets (best-effort, as for a
    /// client's change: gap repair delivers what the bus loses).
    pub(super) async fn announce(&self, ws: Uuid, last: i64, actions: &[SyncAction]) {
        /// Actions per published packet.
        const PACKET: usize = 500;
        let mut from = last;
        for chunk in actions.chunks(PACKET) {
            let to = chunk.last().map_or(from, |a| a.sync_id);
            let packet = Packet {
                from_sync_id: from,
                to_sync_id: to,
                actions: chunk.to_vec(),
            };
            from = to;
            match self.codec.encode(&packet) {
                Ok(bytes) => {
                    if let Err(e) = self.bus.publish(&Self::subject(ws), bytes).await {
                        tracing::warn!(error = %e, "bus publish failed; clients will repair the gap");
                    }
                }
                Err(e) => tracing::error!(error = %e, "encode packet"),
            }
        }
    }

    pub fn subject(ws: Uuid) -> String {
        bus::workspace_subject(ws)
    }

    /// Resolve the caller's principal (groups + role) from membership rows.
    pub async fn principal(&self, ctx: &AuthCtx) -> Result<Principal, EngineError> {
        let ms = self
            .store
            .by_index(
                ctx.workspace_id,
                ModelKind::Membership,
                "user_id",
                ctx.user_id,
            )
            .await?;
        Ok(principal_from(ctx, &ms))
    }

    /// Queue a transaction for group commit and return a handle to await its result.
    ///
    /// Enqueueing happens here, synchronously, so transactions submitted in order are applied
    /// in order (a session can pipeline without awaiting each reply). Per workspace, one leader
    /// drains up to [`MAX_BATCH`] queued transactions and applies them in a single storage
    /// transaction (one savepoint each); an idle queue is served immediately, with no delay.
    pub fn submit(&self, ctx: &AuthCtx, tx: Transaction) -> Pending {
        self.queue(ctx, tx, vec![])
    }

    fn queue(&self, ctx: &AuthCtx, tx: Transaction, expect: Vec<Expect>) -> Pending {
        if tx.ops.len() > MAX_OPS_PER_TX {
            return Pending::Ready(Some(Err(EngineError::BadRequest(
                "too many operations".into(),
            ))));
        }
        let ws = ctx.workspace_id;
        let (reply, rx) = tokio::sync::oneshot::channel();
        let job = Job {
            ctx: ctx.clone(),
            tx,
            expect,
            started: std::time::Instant::now(),
            reply,
        };
        let lead = {
            let mut q = self.queues.lock();
            let q = q.entry(ws).or_default();
            q.jobs.push_back(job);
            !std::mem::replace(&mut q.running, true)
        };
        let mut inline = None;
        if lead {
            match tokio::runtime::Handle::try_current() {
                Ok(h) => {
                    h.spawn(self.clone().lead(ws));
                }
                // No runtime (the deterministic simulation): the awaiting caller leads.
                Err(_) => inline = Some((self.clone(), ws)),
            }
        }
        Pending::Queued { rx, inline }
    }

    pub async fn mutate(&self, ctx: &AuthCtx, tx: Transaction) -> Result<ServerMsg, EngineError> {
        self.submit(ctx, tx).wait().await
    }

    /// [`Engine::mutate`], refused with [`CHANGED_SINCE`] unless every row in `expect` is
    /// still as it was read: checked in the transaction that writes, so nothing can change in
    /// between. Repeating an applied `tx_id` answers as before, whatever the rows are now.
    pub async fn mutate_expecting(
        &self,
        ctx: &AuthCtx,
        tx: Transaction,
        expect: Vec<Expect>,
    ) -> Result<ServerMsg, EngineError> {
        self.queue(ctx, tx, expect).wait().await
    }

    /// May `ctx` change row `id`? Answers the row. A row the caller cannot see is "not found".
    pub async fn check_update(
        &self,
        ctx: &AuthCtx,
        model: ModelKind,
        id: Uuid,
    ) -> Result<Row, EngineError> {
        let p = self.principal(ctx).await?;
        let found = self.store.get(ctx.workspace_id, model, id).await?;
        let row = found
            .filter(|row| authz::can_read(&p, &row.groups))
            .ok_or_else(|| EngineError::BadRequest(format!("no such {}", model.name())))?;
        authz::can_write(
            &p,
            Kind::Update,
            model,
            Some(&row),
            Some(&row),
            &row.groups,
            &row.groups,
        )?;
        Ok(row)
    }

    /// Leader loop for one workspace: drain the queue in batches until it is empty.
    async fn lead(self, ws: Uuid) {
        loop {
            let batch: Vec<Job> = {
                let mut qs = self.queues.lock();
                let Some(q) = qs.get_mut(&ws) else { return };
                let n = q.jobs.len().min(self.max_batch.max(1));
                if n == 0 {
                    qs.remove(&ws);
                    return;
                }
                q.jobs.drain(..n).collect()
            };
            self.run_batch(ws, batch).await;
        }
    }

    async fn run_batch(&self, ws: Uuid, jobs: Vec<Job>) {
        let span = tracing::info_span!(
            "sync.batch",
            workspace = %ws,
            size = jobs.len(),
            from_sync_id = tracing::field::Empty,
            to_sync_id = tracing::field::Empty,
        );
        metrics::histogram!("tracklet_batch_size").record(jobs.len() as f64);
        async {
            match self.try_batch(ws, &jobs).await {
                Ok(replies) => {
                    for (job, r) in jobs.into_iter().zip(replies) {
                        let _ = job.reply.send(Ok(r));
                    }
                }
                // A storage failure aborted the whole storage transaction. Retry the members
                // alone so one poisonous transaction cannot fail its neighbours.
                Err(e) if jobs.len() > 1 => {
                    tracing::warn!(error = %e, "batch failed; retrying transactions individually");
                    for job in jobs {
                        let one = std::slice::from_ref(&job);
                        match self.try_batch(ws, one).await {
                            Ok(mut r) => {
                                let _ = job.reply.send(Ok(r.remove(0)));
                            }
                            Err(e) => {
                                let _ = job.reply.send(Err(e.into()));
                            }
                        }
                    }
                }
                Err(e) => {
                    let _ = jobs.into_iter().next().map(|j| j.reply.send(Err(e.into())));
                }
            }
        }
        .instrument(span)
        .await
    }

    /// One storage transaction for `jobs`: lock, apply each under its own savepoint, commit,
    /// publish one packet. Returns one reply per job, in order.
    async fn try_batch(&self, ws: Uuid, jobs: &[Job]) -> Result<Vec<ServerMsg>, StoreError> {
        let mut st = self.store.begin(ws).await?;
        let last = st.lock().await?;
        let ids: Vec<Uuid> = jobs.iter().map(|j| j.tx.tx_id).collect();
        st.prefetch_tx_results(&ids).await?;
        let mut cursor = last;
        let mut drafts: Vec<SyncAction> = vec![];
        let mut replies = Vec::with_capacity(jobs.len());
        let mut accepted = 0u64;
        let mut rejected = 0u64;
        for job in jobs {
            let span = tracing::info_span!(
                "sync.mutate",
                tx_id = %job.tx.tx_id,
                workspace = %ws,
                ops = job.tx.ops.len(),
                sync_id = tracing::field::Empty,
            );
            let r = self
                .apply_one(&mut *st, ws, job, &mut cursor, &mut drafts)
                .instrument(span)
                .await?;
            match &r {
                ServerMsg::Ack { .. } => accepted += 1,
                _ => rejected += 1,
            }
            replies.push(r);
        }
        let cur = tracing::Span::current();
        cur.record("from_sync_id", last);
        cur.record("to_sync_id", cursor);
        st.commit().await?;
        if !drafts.is_empty() {
            let pkt = Packet {
                from_sync_id: last,
                to_sync_id: cursor,
                actions: drafts,
            };
            match self.codec.encode(&pkt) {
                Ok(bytes) => {
                    if let Err(e) = self.bus.publish(&Self::subject(ws), bytes).await {
                        tracing::warn!(error = %e, "bus publish failed; clients will repair the gap");
                    }
                }
                Err(e) => tracing::error!(error = %e, "encode packet"),
            }
        }
        metrics::counter!("tracklet_mutations_total").increment(accepted);
        metrics::counter!("tracklet_mutations_rejected_total").increment(rejected);
        for job in jobs {
            metrics::histogram!("tracklet_mutation_seconds")
                .record(job.started.elapsed().as_secs_f64());
        }
        Ok(replies)
    }

    /// Apply one client transaction inside the open storage transaction. Its writes live in a
    /// savepoint: a rejection rolls back only itself and records the rejection result.
    async fn apply_one(
        &self,
        st: &mut dyn StoreTx,
        ws: Uuid,
        job: &Job,
        cursor: &mut i64,
        drafts: &mut Vec<SyncAction>,
    ) -> Result<ServerMsg, StoreError> {
        let (ctx, tx) = (&job.ctx, &job.tx);
        if let Some(prev) = st.tx_result(tx.tx_id).await? {
            return Ok(reply(tx.tx_id, &prev));
        }
        let ms = st
            .find(ModelKind::Membership, "user_id", ctx.user_id)
            .await?;
        let principal = principal_from(ctx, &ms);
        let ts = self.clock.now_ms();
        let mut changed = false;
        for expect in &job.expect {
            let now = st.get(expect.model, expect.id).await?;
            changed |= now.map(|row| row.fields) != expect.fields;
        }
        if changed {
            let r = StoredTx {
                ok: false,
                sync_id: *cursor,
                error: Some(CHANGED_SINCE.into()),
            };
            st.record_tx(tx.tx_id, r.clone()).await?;
            return Ok(reply(tx.tx_id, &r));
        }
        // Someone's write that changes or removes an owner's own membership must leave the
        // workspace an owner (TRK-196). The server's own writes (deleting a workspace) are free.
        let mut owner_at_stake = false;
        if !principal.system {
            for op in &tx.ops {
                let (model, id) = op.target();
                if model == ModelKind::Membership && !matches!(op, Op::Insert { .. }) {
                    let row = st.get(model, id).await?;
                    owner_at_stake |= row.as_ref().is_some_and(integrity::workspace_owner);
                }
            }
        }
        st.savepoint().await?;
        let (outcome, mut mine) = {
            let mut w = Work {
                tx: &mut *st,
                ws,
                p: &principal,
                ts,
                tx_id: tx.tx_id,
                drafts: vec![],
                derived: 0,
                touched: BTreeMap::new(),
                moves: moves::Moves::of(&tx.ops),
            };
            let mut outcome: Result<(), Reject> = Ok(());
            for op in &tx.ops {
                if let Err(e) = w.apply(op).await {
                    outcome = Err(e);
                    break;
                }
            }
            if outcome.is_ok() {
                outcome = w.finish_moves().await;
            }
            if outcome.is_ok() {
                outcome = w.finish_covering().await;
            }
            if outcome.is_ok() && owner_at_stake {
                outcome = w.keep_an_owner().await;
            }
            (outcome, std::mem::take(&mut w.drafts))
        };
        match outcome {
            Err(Reject::Store(e)) => Err(e),
            Err(Reject::Msg(m)) => {
                st.rollback_savepoint().await?;
                let r = StoredTx {
                    ok: false,
                    sync_id: *cursor,
                    error: Some(m),
                };
                st.record_tx(tx.tx_id, r.clone()).await?;
                Ok(reply(tx.tx_id, &r))
            }
            Ok(()) => {
                for (i, a) in mine.iter_mut().enumerate() {
                    a.sync_id = *cursor + 1 + i as i64;
                }
                let to = *cursor + mine.len() as i64;
                tracing::Span::current().record("sync_id", to);
                let r = StoredTx {
                    ok: true,
                    sync_id: to,
                    error: None,
                };
                st.append(mine.clone()).await?;
                st.release_savepoint().await?;
                st.record_tx(tx.tx_id, r.clone()).await?;
                *cursor = to;
                drafts.extend(mine);
                Ok(reply(tx.tx_id, &r))
            }
        }
    }

    /// Everything the principal may see, highest priority first, plus the sync_id it reflects.
    pub async fn bootstrap(
        &self,
        ctx: &AuthCtx,
    ) -> Result<(i64, Vec<Uuid>, Vec<Row>), EngineError> {
        let p = self.principal(ctx).await?;
        if p.role.is_none() && !ctx.system {
            return Err(Denied("not a member".into()).into());
        }
        let (sid, mut rows) = self.store.snapshot(ctx.workspace_id, &p.groups).await?;
        // Priority: structural data and the user's open assigned issues first, the rest after.
        let rank = |r: &Row| -> u8 {
            match r.model {
                ModelKind::Workspace
                | ModelKind::Team
                | ModelKind::User
                | ModelKind::Membership
                | ModelKind::WorkflowState => 0,
                ModelKind::Issue if r.id_field("assignee_id") == Some(ctx.user_id) => 1,
                ModelKind::Notification
                | ModelKind::View
                | ModelKind::Label
                | ModelKind::Project
                | ModelKind::Milestone
                | ModelKind::ProjectUpdate
                | ModelKind::ProjectMember
                | ModelKind::ProjectTeam
                | ModelKind::CycleRule
                | ModelKind::TeamEstimate
                | ModelKind::IssueTemplate
                | ModelKind::RecurringIssue
                | ModelKind::Initiative
                | ModelKind::InitiativeProject
                | ModelKind::InitiativeUpdate
                | ModelKind::InitiativePlan
                | ModelKind::Dashboard
                | ModelKind::TeamProfile
                | ModelKind::CycleArchive
                | ModelKind::NotificationState
                | ModelKind::Reminder
                | ModelKind::EmailPrefs
                | ModelKind::Document
                | ModelKind::DocumentSubscription
                | ModelKind::IssueSubscription
                | ModelKind::UserAvatar
                | ModelKind::ProjectIcon
                | ModelKind::UserBlock
                | ModelKind::SavedDraft
                | ModelKind::Favorite
                | ModelKind::CycleAutoAdd
                | ModelKind::CycleNote
                | ModelKind::Cycle => 2,
                ModelKind::Issue => 3,
                _ => 4,
            }
        };
        rows.sort_by_key(|r| (rank(r), r.model, r.id));
        Ok((sid, p.groups, rows))
    }

    /// Lazy-load: rows matching index keys, filtered by group.
    pub async fn batch(&self, ctx: &AuthCtx, req: &BatchRequest) -> Result<Vec<Row>, EngineError> {
        if req.keys.len() > 500 {
            return Err(EngineError::BadRequest("batch too large".into()));
        }
        let p = self.principal(ctx).await?;
        let mut out = BTreeMap::new();
        for k in &req.keys {
            let Some(fm) = meta(k.model).field(&k.index_key).filter(|f| f.indexed) else {
                return Err(EngineError::BadRequest(format!(
                    "`{}` is not an indexed field of {}",
                    k.index_key,
                    k.model.name()
                )));
            };
            for r in self
                .store
                .by_index(ctx.workspace_id, k.model, fm.name, k.value)
                .await?
            {
                if authz::can_read(&p, &r.groups) {
                    out.insert((r.model, r.id), r);
                }
            }
        }
        Ok(out.into_values().collect())
    }

    /// Filtered log range `(from, to]` for gap repair and catch-up.
    pub async fn range(
        &self,
        ctx: &AuthCtx,
        groups: &[Uuid],
        from: i64,
        to: i64,
    ) -> Result<Vec<Packet>, EngineError> {
        if to - from > 100_000 {
            return Err(EngineError::BadRequest("range too large".into()));
        }
        let min = self.store.min_retained(ctx.workspace_id).await?;
        if from < min {
            return Err(EngineError::BadRequest(
                "range no longer retained; bootstrap".into(),
            ));
        }
        let mut out = vec![];
        let mut cursor = from;
        while cursor < to {
            let acts = self
                .store
                .actions(ctx.workspace_id, cursor, to, 1000)
                .await?;
            let upto = if acts.len() == 1000 {
                acts.last().map_or(to, |a| a.sync_id)
            } else {
                to
            };
            let filtered = acts
                .into_iter()
                .filter(|a| a.groups.iter().any(|g| groups.contains(g)))
                .collect();
            out.push(Packet {
                from_sync_id: cursor,
                to_sync_id: upto,
                actions: filtered,
            });
            cursor = upto;
        }
        Ok(out)
    }
}

pub fn principal_from(ctx: &AuthCtx, memberships: &[Row]) -> Principal {
    let (groups, role) = authz::groups_from_memberships(ctx.workspace_id, ctx.user_id, memberships);
    Principal {
        user_id: ctx.user_id,
        workspace_id: ctx.workspace_id,
        groups,
        role,
        scopes: ctx.scopes,
        system: ctx.system,
    }
}

/// Standard ops for a new team: the team, default workflow states and membership of `members`.
pub fn default_team_ops(
    team_id: Uuid,
    name: &str,
    key: &str,
    created_at: i64,
    members: &[Uuid],
) -> Vec<Op> {
    let mut ops = vec![Op::Insert {
        model: ModelKind::Team,
        id: team_id,
        fields: Team {
            id: team_id,
            name: name.into(),
            key: key.into(),
            created_at,
        }
        .to_fields(),
    }];
    let states = [
        ("Backlog", STATE_BACKLOG, "#8b8fa3"),
        ("Todo", STATE_TODO, "#c7c9d6"),
        ("In Progress", STATE_STARTED, "#e5a50a"),
        ("Done", STATE_DONE, "#30a46c"),
        ("Canceled", STATE_CANCELED, "#6e6e80"),
    ];
    let mut prev: Option<String> = None;
    for (i, (n, k, c)) in states.iter().enumerate() {
        let pos = fracindex::between(prev.as_deref(), None);
        prev = Some(pos.clone());
        let id = Uuid::new_v5(&NS, format!("{team_id}/state/{i}").as_bytes());
        ops.push(Op::Insert {
            model: ModelKind::WorkflowState,
            id,
            fields: WorkflowState {
                id,
                team_id,
                name: (*n).into(),
                kind: *k,
                position: pos,
                color: (*c).into(),
            }
            .to_fields(),
        });
    }
    for u in members {
        let id = Uuid::new_v5(&NS, format!("{team_id}/member/{u}").as_bytes());
        ops.push(Op::Insert {
            model: ModelKind::Membership,
            id,
            fields: Membership {
                id,
                user_id: *u,
                team_id: Some(team_id),
                role: ROLE_MEMBER,
            }
            .to_fields(),
        });
    }
    ops
}
