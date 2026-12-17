//! Model metadata: fields, references, load strategy, sync groups.
use crate::value::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! kinds {
    ($($k:ident => $s:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum ModelKind { $($k),* }
        impl ModelKind {
            pub const ALL: &'static [ModelKind] = &[$(ModelKind::$k),*];
            pub const fn name(self) -> &'static str { match self { $(ModelKind::$k => $s),* } }
            pub fn from_name(s: &str) -> Option<ModelKind> { match s { $($s => Some(ModelKind::$k),)* _ => None } }
        }
    };
}
kinds! {
    Workspace => "workspace", Team => "team", User => "user", Membership => "membership",
    WorkflowState => "workflow_state", Issue => "issue", IssueRelation => "issue_relation",
    Label => "label", Project => "project", Cycle => "cycle", Comment => "comment",
    IssueHistory => "issue_history", Notification => "notification", View => "view",
    Attachment => "attachment", Milestone => "milestone", ProjectUpdate => "project_update",
    IssueMilestone => "issue_milestone", ProjectMember => "project_member", ProjectTeam => "project_team",
    CycleRule => "cycle_rule", NotificationState => "notification_state", TeamEstimate => "team_estimate",
    Reaction => "reaction", IssueTemplate => "issue_template",
    Initiative => "initiative", InitiativeProject => "initiative_project",
    InitiativeUpdate => "initiative_update", GitLink => "git_link",
    IssueActivity => "issue_activity", TeamAutomation => "team_automation",
    IssueTrash => "issue_trash",
    TeamTriage => "team_triage", IssueTriage => "issue_triage",
    TeamDisplay => "team_display",
    ProjectPlan => "project_plan", ProjectDependency => "project_dependency",
    RecurringIssue => "recurring_issue", Reminder => "reminder", EmailPrefs => "email_prefs",
    Document => "document", DocumentVersion => "document_version",
    DocumentComment => "document_comment", DocumentSubscription => "document_subscription", SavedDraft => "saved_draft",
    CycleAutoAdd => "cycle_auto_add", CycleNote => "cycle_note",
    InitiativePlan => "initiative_plan", Dashboard => "dashboard",
    TeamProfile => "team_profile", CycleArchive => "cycle_archive",
    Favorite => "favorite",
    ExternalLink => "external_link",
    IssueWorkspace => "issue_workspace",
    IssueDescriptionVersion => "issue_description_version",
    IssueSubscription => "issue_subscription",
    UserAvatar => "user_avatar",
    ProjectIcon => "project_icon",
    UserBlock => "user_block",
    IssueCheckpoint => "issue_checkpoint",
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadStrategy {
    /// Part of the bootstrap; always in memory.
    Instant,
    /// Loaded on demand by index key (BatchLoader).
    Lazy,
    /// Bootstrapped for a subset only (e.g. open issues), rest on demand.
    Partial,
}

/// How a row's sync groups are derived from its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupRule {
    /// The workspace group.
    Workspace,
    /// The team group in the given `Id` field.
    Team(&'static str),
    /// The team group of the row's own id (the Team model).
    SelfTeam,
    /// Team group when the `OptId` field is set, otherwise the workspace group.
    TeamOrWorkspace(&'static str),
    /// The private group of the user in the given field.
    User(&'static str),
    /// Workspace group when the bool field is true, else the owner's private group.
    SharedOrUser {
        shared: &'static str,
        owner: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct FieldMeta {
    pub name: &'static str,
    pub ty: FieldType,
    pub reference: Option<ModelKind>,
    pub indexed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ModelMeta {
    pub kind: ModelKind,
    pub fields: &'static [FieldMeta],
    pub load: LoadStrategy,
    pub group: GroupRule,
}

impl ModelMeta {
    pub fn field(&self, name: &str) -> Option<&FieldMeta> {
        self.fields.iter().find(|f| f.name == name)
    }
}

pub trait Entity: Sized {
    const META: ModelMeta;
    fn to_fields(&self) -> Fields;
    fn from_fields(f: &Fields) -> Option<Self>;
    fn id(&self) -> Uuid;
}

// ---- compile-time schema hash (FNV-1a 64) ----
const fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x100000001b3);
        i += 1;
    }
    h
}
const fn group_tag(g: GroupRule) -> (u8, &'static str, &'static str) {
    match g {
        GroupRule::Workspace => (0, "", ""),
        GroupRule::Team(f) => (1, f, ""),
        GroupRule::SelfTeam => (2, "", ""),
        GroupRule::TeamOrWorkspace(f) => (3, f, ""),
        GroupRule::User(f) => (4, f, ""),
        GroupRule::SharedOrUser { shared, owner } => (5, shared, owner),
    }
}
const fn hash_meta(mut h: u64, m: &ModelMeta) -> u64 {
    h = fnv(h, m.kind.name().as_bytes());
    h = fnv(h, &[m.load as u8]);
    let (t, a, b) = group_tag(m.group);
    h = fnv(h, &[t]);
    h = fnv(h, a.as_bytes());
    h = fnv(h, b.as_bytes());
    let mut i = 0;
    while i < m.fields.len() {
        let f = &m.fields[i];
        h = fnv(h, f.name.as_bytes());
        h = fnv(h, &[f.ty.tag(), f.indexed as u8]);
        if let Some(r) = f.reference {
            h = fnv(h, r.name().as_bytes());
        }
        i += 1;
    }
    h
}
pub const fn compute_schema_hash(metas: &[&ModelMeta]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut i = 0;
    while i < metas.len() {
        h = hash_meta(h, metas[i]);
        i += 1;
    }
    h
}

/// Stable namespace for deterministic ids (role groups etc.).
pub const NS: Uuid = Uuid::from_u128(0x7f3a_9c1e_5d24_4b87_a1c0_3e9d_52f6_b8a4);
