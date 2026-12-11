//! Entity structs, generated together with their metadata.
use crate::meta::*;
use crate::value::*;
use uuid::Uuid;

macro_rules! entity {
    ($name:ident, $kind:ident, $load:ident, $group:expr, {
        $( $f:ident : $t:ty , $r:expr , $idx:expr ; )*
    }) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name { $( pub $f: $t ),* }
        impl Entity for $name {
            const META: ModelMeta = ModelMeta {
                kind: ModelKind::$kind,
                load: LoadStrategy::$load,
                group: $group,
                fields: &[ $( FieldMeta { name: stringify!($f), ty: <$t as FieldValue>::TY, reference: $r, indexed: $idx } ),* ],
            };
            fn to_fields(&self) -> Fields {
                let mut m = Fields::new();
                $( m.insert(stringify!($f).to_string(), FieldValue::to_value(&self.$f)); )*
                m
            }
            fn from_fields(f: &Fields) -> Option<Self> {
                Some(Self { $( $f: <$t as FieldValue>::from_value(f.get(stringify!($f))?)? ),* })
            }
            fn id(&self) -> Uuid { self.id }
        }
    };
}
use ModelKind as K;

entity!(Workspace, Workspace, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; name: String, None, false; slug: String, None, false; created_at: i64, None, false;
});
entity!(Team, Team, Instant, GroupRule::SelfTeam, {
    id: Uuid, None, false; name: String, None, false; key: String, None, false; created_at: i64, None, false;
});
entity!(User, User, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; name: String, None, false; email: String, None, false;
    color: String, None, false; kind: i64, None, false; created_at: i64, None, false;
});
entity!(Membership, Membership, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; team_id: Option<Uuid>, Some(K::Team), true; role: i64, None, false;
});
entity!(WorkflowState, WorkflowState, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; name: String, None, false;
    kind: i64, None, false; position: String, None, false; color: String, None, false;
});
entity!(Issue, Issue, Partial, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; number: i64, None, false;
    title: String, None, false; description: LoroBytes, None, false;
    state_id: Uuid, Some(K::WorkflowState), true; priority: i64, None, false;
    assignee_id: Option<Uuid>, Some(K::User), true; delegate_agent_id: Option<Uuid>, Some(K::User), true;
    label_ids: Vec<Uuid>, Some(K::Label), true; estimate: Option<i64>, None, false; due_date: Option<i64>, None, false;
    parent_id: Option<Uuid>, Some(K::Issue), true; project_id: Option<Uuid>, Some(K::Project), true;
    cycle_id: Option<Uuid>, Some(K::Cycle), true; sort_key: String, None, false;
    creator_id: Uuid, Some(K::User), false; created_at: i64, None, false; archived_at: Option<i64>, None, false;
});
entity!(IssueRelation, IssueRelation, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    related_issue_id: Uuid, Some(K::Issue), true; kind: i64, None, false;
});
entity!(Label, Label, Instant, GroupRule::TeamOrWorkspace("team_id"), {
    id: Uuid, None, false; team_id: Option<Uuid>, Some(K::Team), true; name: String, None, false; color: String, None, false;
});
entity!(Project, Project, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; name: String, None, false; summary: String, None, false; state: i64, None, false;
    lead_id: Option<Uuid>, Some(K::User), false; start_date: Option<i64>, None, false; target_date: Option<i64>, None, false;
    color: String, None, false; archived_at: Option<i64>, None, false;
});
entity!(Cycle, Cycle, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; number: i64, None, false;
    name: String, None, false; starts_at: i64, None, false; ends_at: i64, None, false;
});
entity!(Comment, Comment, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    author_id: Uuid, Some(K::User), false; body: LoroBytes, None, false; parent_id: Option<Uuid>, Some(K::Comment), false;
    created_at: i64, None, false;
});
entity!(IssueHistory, IssueHistory, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    actor_id: Uuid, Some(K::User), false; field: String, None, false;
    from_value: Option<String>, None, false; to_value: Option<String>, None, false; created_at: i64, None, false;
});
entity!(Notification, Notification, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; kind: i64, None, false;
    issue_id: Option<Uuid>, Some(K::Issue), false; actor_id: Uuid, Some(K::User), false;
    read_at: Option<i64>, None, false; created_at: i64, None, false;
});
entity!(View, View, Instant, GroupRule::SharedOrUser { shared: "shared", owner: "owner_id" }, {
    id: Uuid, None, false; owner_id: Uuid, Some(K::User), true; team_id: Option<Uuid>, Some(K::Team), false;
    name: String, None, false; filter: String, None, false; shared: bool, None, false;
});
entity!(Attachment, Attachment, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    filename: String, None, false; size: i64, None, false; content_type: String, None, false;
    s3_key: String, None, false; creator_id: Uuid, Some(K::User), false; created_at: i64, None, false;
});

// ---- Feature wave D: projects, cycles and inbox extensions. Added as new entities (rather than
// new Issue/Notification fields) so rows written before the schema bump keep decoding.
entity!(Milestone, Milestone, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; project_id: Uuid, Some(K::Project), true; name: String, None, false;
    description: Option<String>, None, false; target_date: Option<i64>, None, false;
    sort_key: String, None, false; completed_at: Option<i64>, None, false;
});
entity!(ProjectUpdate, ProjectUpdate, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; project_id: Uuid, Some(K::Project), true; author_id: Uuid, Some(K::User), false;
    health: i64, None, false; body: String, None, false; created_at: i64, None, false;
});
// Links one issue to at most one milestone; id is `issue_milestone_id(issue)` so writes are idempotent.
entity!(IssueMilestone, IssueMilestone, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    milestone_id: Option<Uuid>, Some(K::Milestone), true;
});
entity!(ProjectMember, ProjectMember, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; project_id: Uuid, Some(K::Project), true; user_id: Uuid, Some(K::User), true;
});
entity!(ProjectTeam, ProjectTeam, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; project_id: Uuid, Some(K::Project), true; team_id: Uuid, Some(K::Team), true;
});
// Per-team cycle automation (one row per team, id = `cycle_rule_id(team)`).
entity!(CycleRule, CycleRule, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; cadence_weeks: i64, None, false;
    auto_start: bool, None, false; cooldown_days: i64, None, false; rollover: bool, None, false;
});
// Per-user triage state of a notification (snooze/archive), id = `notification_state_id(notification)`.
entity!(NotificationState, NotificationState, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; notification_id: Uuid, None, true;
    snoozed_until: Option<i64>, None, false; archived_at: Option<i64>, None, false;
});

// Per-team estimate scale (one row per team, id = `team_estimate_id(team)`; no row = Fibonacci).
// A separate entity so team rows written before it keep decoding.
entity!(TeamEstimate, TeamEstimate, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; scale: i64, None, false;
});

// Emoji reaction on an issue (`comment_id` unset) or on one of its comments. Rows are immutable:
// a toggle inserts or deletes the row whose id is `reaction_id(user, issue, comment, emoji)`, so
// concurrent toggles converge and one user cannot react twice with the same emoji.
entity!(Reaction, Reaction, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    comment_id: Option<Uuid>, Some(K::Comment), true; user_id: Uuid, Some(K::User), true;
    emoji: String, None, false; created_at: i64, None, false;
});

// A reusable starting point for new issues, of one team or (`team_id` unset) of the whole
// workspace. Its text is plain (a template is edited as a form and saved whole); `sub_issues`
// holds one sub-issue title per line. References are indexed so a delete can detach them.
entity!(IssueTemplate, IssueTemplate, Instant, GroupRule::TeamOrWorkspace("team_id"), {
    id: Uuid, None, false; team_id: Option<Uuid>, Some(K::Team), true; name: String, None, false;
    title: String, None, false; description: String, None, false; priority: i64, None, false;
    state_id: Option<Uuid>, Some(K::WorkflowState), true; assignee_id: Option<Uuid>, Some(K::User), true;
    label_ids: Vec<Uuid>, Some(K::Label), true; project_id: Option<Uuid>, Some(K::Project), true;
    estimate: Option<i64>, None, false; sub_issues: String, None, false; created_at: i64, None, false;
});

// A goal above projects. `status` is one of `INITIATIVE_*`. The app deletes by archiving, so that
// undo (on any device) gets the row back with its projects and updates; a hard delete cascades.
entity!(Initiative, Initiative, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; name: String, None, false; summary: String, None, false;
    description: String, None, false; status: i64, None, false;
    owner_id: Option<Uuid>, Some(K::User), true; target_date: Option<i64>, None, false;
    color: String, None, false; created_at: i64, None, false; archived_at: Option<i64>, None, false;
});
// One project of an initiative (a project may serve several); id = `initiative_project_id`, so
// adding twice (two devices, an offline replay) converges on one row.
entity!(InitiativeProject, InitiativeProject, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; initiative_id: Uuid, Some(K::Initiative), true;
    project_id: Uuid, Some(K::Project), true;
});
entity!(InitiativeUpdate, InitiativeUpdate, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; initiative_id: Uuid, Some(K::Initiative), true;
    author_id: Uuid, Some(K::User), false; health: i64, None, false; body: String, None, false;
    created_at: i64, None, false;
});

// A pull request, branch or commit on GitHub that names an issue. Written only by the server's
// GitHub integration; `source_id` (see `git_source_id`) finds every issue one of them names, and
// the id is `git_link_id(issue, source)`.
entity!(GitLink, GitLink, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    source_id: Uuid, None, true; kind: i64, None, false; repo: String, None, false;
    number: i64, None, false; reference: String, None, false; title: String, None, false;
    url: String, None, false; state: i64, None, false; closing: bool, None, false;
    created_at: i64, None, false; source_updated_at: i64, None, false;
});

// A merge request, branch or commit (later, another product's item) that names an issue, from a
// connector other than GitHub (ADR 0031): `GitLink`'s fields plus `provider` ("gitlab"). Written
// only by the server; the id is `external_link_id(issue, source)`, the source
// `external_source_id`. Appended last, so builds without it never receive it.
entity!(ExternalLink, ExternalLink, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    source_id: Uuid, None, true; provider: String, None, false; kind: i64, None, false;
    repo: String, None, false; number: i64, None, false; reference: String, None, false;
    title: String, None, false; url: String, None, false; state: i64, None, false;
    closing: bool, None, false; created_at: i64, None, false; source_updated_at: i64, None, false;
});

// When an issue last changed and since when it has had its status: one row per issue, id =
// `issue_activity_id(issue)`, written only by the server. A separate entity, so issue rows written
// before it keep decoding; an issue without a row counts from its creation.
entity!(IssueActivity, IssueActivity, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    updated_at: i64, None, false; state_since: i64, None, false;
});

// When a team's issues close and archive by themselves (one row per team, id =
// `team_automation_id`; no row, or zero days, = never). A separate entity so team rows written
// before it keep decoding.
entity!(TeamAutomation, TeamAutomation, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; close_after_days: i64, None, false;
    archive_after_days: i64, None, false;
});

pub fn team_automation_id(team: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("team_automation:{team}").as_bytes())
}

/// The actor that signs what the server does by itself (no account).
pub fn automation_actor_id(ws: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("automation:{ws}").as_bytes())
}

// A deleted issue, kept `TRASH_DAYS` days: the app archives the issue and adds this row (id =
// `issue_trash_id(issue)`), so that restoring brings everything back and works offline. The server
// stamps `deleted_at` and deletes the issue for good when its time is up.
entity!(IssueTrash, IssueTrash, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    deleted_at: i64, None, false;
});

/// How long a deleted issue can be restored.
pub const TRASH_DAYS: i64 = 30;

pub fn issue_trash_id(issue: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("issue_trash:{issue}").as_bytes())
}

// Whether a team has a triage queue (one row per team, id = `team_triage_id`; no row = none), and
// whether an issue needs a priority before it leaves it.
entity!(TeamTriage, TeamTriage, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; enabled: bool, None, false;
    require_priority: bool, None, false;
});

// An issue waiting in its team's triage queue (id = `issue_triage_id(issue)`). It keeps an
// ordinary status, so older apps show it where it would be anyway. Accepting, declining or any
// change of status removes the row; `snoozed_until` hides it from the queue until then.
entity!(IssueTriage, IssueTriage, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    snoozed_until: Option<i64>, None, false;
});

pub fn team_triage_id(team: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("team_triage:{team}").as_bytes())
}

pub fn issue_triage_id(issue: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("issue_triage:{issue}").as_bytes())
}

// The display options a team's list and board open with for everyone who has not chosen their
// own (one row per team, id = `team_display_id`). `display` is the app's JSON.
entity!(TeamDisplay, TeamDisplay, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; display: String, None, false;
});

pub fn team_display_id(team: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("team_display:{team}").as_bytes())
}

// A project's priority and labels (workspace labels), one row per project, id =
// `project_plan_id`. A separate entity so project rows written before it keep decoding.
entity!(ProjectPlan, ProjectPlan, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; project_id: Uuid, Some(K::Project), true; priority: i64, None, false;
    label_ids: Vec<Uuid>, Some(K::Label), true;
});

// `blocker_id` must finish before `project_id` can; id = `project_dependency_id`.
entity!(ProjectDependency, ProjectDependency, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; project_id: Uuid, Some(K::Project), true;
    blocker_id: Uuid, Some(K::Project), true;
});

pub fn project_plan_id(project: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("project_plan:{project}").as_bytes())
}

pub fn project_dependency_id(blocker: Uuid, project: Uuid) -> Uuid {
    Uuid::new_v5(
        &NS,
        format!("project_dependency:{blocker}:{project}").as_bytes(),
    )
}

// An issue filed again and again. `last_due` is the due date of the latest one; the server
// files the next once that day has passed. Occurrences are counted from `anchor` (`recurrence`);
// `description` is markdown.
entity!(RecurringIssue, RecurringIssue, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; title: String, None, false;
    description: String, None, false; priority: i64, None, false;
    assignee_id: Option<Uuid>, Some(K::User), true; label_ids: Vec<Uuid>, Some(K::Label), true;
    project_id: Option<Uuid>, Some(K::Project), true; estimate: Option<i64>, None, false;
    unit: i64, None, false; every: i64, None, false; anchor: i64, None, false;
    last_due: i64, None, false; creator_id: Uuid, Some(K::User), false; created_at: i64, None, false;
});

/// The id of the issue a recurrence files for the day `due`: filing it twice is one issue.
pub fn recurrence_issue_id(recurrence: Uuid, due: i64) -> Uuid {
    Uuid::new_v5(&NS, format!("recurrence:{recurrence}:{due}").as_bytes())
}

// "Remind me about this issue at `due_at`" (ms), private to its user, one per user and issue
// (id = `reminder_id`). The server turns it into a notification and removes it. `queue_id` is
// the workspace, so that the server finds the pending ones by index.
entity!(Reminder, Reminder, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; issue_id: Uuid, Some(K::Issue), true;
    due_at: i64, None, false; queue_id: Uuid, Some(K::Workspace), true; created_at: i64, None, false;
});

pub fn reminder_id(user: Uuid, issue: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("reminder:{user}:{issue}").as_bytes())
}

// Which notifications a person gets by email (one row per person, id = `email_prefs_id`; no row
// = none). `kinds` has bit n for `Notification.kind` n; `digest` gathers them, longer for what
// is less urgent. `queue_id` is the workspace, so that the server finds the rows by index.
entity!(EmailPrefs, EmailPrefs, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; queue_id: Uuid, Some(K::Workspace), true;
    enabled: bool, None, false; digest: bool, None, false; kinds: i64, None, false;
});

pub fn email_prefs_id(user: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("email_prefs:{user}").as_bytes())
}

/// Assignments, mentions and reminders.
pub const EMAIL_KINDS_DEFAULT: i64 = 1 | (1 << 1) | (1 << NOTIFICATION_REMINDER);

// A document of a team (or, with no `team_id`, of the workspace), optionally shown on a
// project or an issue. `content` is rich text edited together, like an issue's description. A
// template is a document new ones start from.
entity!(Document, Document, Instant, GroupRule::TeamOrWorkspace("team_id"), {
    id: Uuid, None, false; team_id: Option<Uuid>, Some(K::Team), true;
    project_id: Option<Uuid>, Some(K::Project), true; issue_id: Option<Uuid>, Some(K::Issue), true;
    title: String, None, false; content: LoroBytes, None, false;
    creator_id: Uuid, Some(K::User), false; created_at: i64, None, false;
    archived_at: Option<i64>, None, false; is_template: bool, None, false;
});

// What a document held after a stretch of somebody's edits; written by the server.
entity!(DocumentVersion, DocumentVersion, Lazy, GroupRule::TeamOrWorkspace("team_id"), {
    id: Uuid, None, false; team_id: Option<Uuid>, Some(K::Team), true;
    document_id: Uuid, Some(K::Document), true; title: String, None, false;
    content: LoroBytes, None, false; author_id: Uuid, Some(K::User), false;
    created_at: i64, None, false;
});

// A comment on a passage of a document: `quote` is the text it is about and `offset` where that
// was (in characters). A reply names the comment it answers.
entity!(DocumentComment, DocumentComment, Lazy, GroupRule::TeamOrWorkspace("team_id"), {
    id: Uuid, None, false; team_id: Option<Uuid>, Some(K::Team), true;
    document_id: Uuid, Some(K::Document), true; author_id: Uuid, Some(K::User), false;
    parent_id: Option<Uuid>, Some(K::DocumentComment), false; quote: String, None, false;
    offset: i64, None, false; body: String, None, false; resolved_at: Option<i64>, None, false;
    created_at: i64, None, false;
});

// "Tell me when this document changes" (id = `document_subscription_id`).
entity!(DocumentSubscription, DocumentSubscription, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true;
    document_id: Uuid, Some(K::Document), true;
});

pub fn document_subscription_id(user: Uuid, document: Uuid) -> Uuid {
    Uuid::new_v5(
        &NS,
        format!("document_subscription:{user}:{document}").as_bytes(),
    )
}

// A new issue not yet created, private to its user and followed across devices. `data` is the
// app's JSON of the composer.
entity!(SavedDraft, SavedDraft, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; data: String, None, false;
    updated_at: i64, None, false;
});

// Whether an issue of the team that is started, or completed, without a cycle joins the
// current one (one row per team, id = `cycle_auto_add_id`; no row = neither).
entity!(CycleAutoAdd, CycleAutoAdd, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; started: bool, None, false;
    completed: bool, None, false;
});

pub fn cycle_auto_add_id(team: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("cycle_auto_add:{team}").as_bytes())
}

// What a cycle is about (one row per cycle, id = `cycle_note_id`).
entity!(CycleNote, CycleNote, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; cycle_id: Uuid, Some(K::Cycle), true;
    description: String, None, false;
});

/// The id of cycle `number` of `team`, so that two who create it make the same row.
pub fn cycle_id(team: Uuid, number: i64) -> Uuid {
    Uuid::new_v5(&NS, format!("cycle:{team}:{number}").as_bytes())
}

pub fn cycle_note_id(cycle: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("cycle_note:{cycle}").as_bytes())
}

// What an initiative sits under, its priority and its workspace labels (one row per
// initiative, id = `initiative_plan_id`).
entity!(InitiativePlan, InitiativePlan, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; initiative_id: Uuid, Some(K::Initiative), true;
    parent_id: Option<Uuid>, Some(K::Initiative), true; priority: i64, None, false;
    label_ids: Vec<Uuid>, Some(K::Label), true;
});

pub fn initiative_plan_id(initiative: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("initiative_plan:{initiative}").as_bytes())
}

// Several charts kept together, seen by the whole workspace. `tiles` is the app's JSON; each
// viewer's charts count only the issues that viewer can read.
entity!(Dashboard, Dashboard, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; name: String, None, false; tiles: String, None, false;
    creator_id: Uuid, Some(K::User), false; created_at: i64, None, false;
});

/// Longest `Dashboard.tiles`, in bytes.
pub const MAX_DASHBOARD_BYTES: usize = 20_000;

// How a team looks and what it sits under (one row per team, id = `team_profile_id`).
// `inherits` says what a sub-team takes from `parent_id` (`INHERIT_*`); the server keeps copies
// of it in the sub-team. The parent and what is inherited are chosen when the row is made.
entity!(TeamProfile, TeamProfile, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true;
    parent_id: Option<Uuid>, Some(K::Team), true; inherits: i64, None, false;
    icon: String, None, false; color: String, None, false;
});

pub const INHERIT_STATUSES: i64 = 1;
pub const INHERIT_LABELS: i64 = 2;
pub const INHERIT_TEMPLATES: i64 = 4;
pub const INHERIT_CYCLES: i64 = 8;
pub const INHERIT_ALL: i64 = 15;

pub fn team_profile_id(team: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("team_profile:{team}").as_bytes())
}

/// The id under which sub-team `team` holds its copy of the parent's row `source`.
pub fn mirror_id(team: Uuid, source: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("mirror:{team}:{source}").as_bytes())
}

// A finished cycle put away: it leaves the lists until restored, which removes the row (one
// per cycle, id = `cycle_archive_id`).
entity!(CycleArchive, CycleArchive, Instant, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; cycle_id: Uuid, Some(K::Cycle), true;
    archived_at: i64, None, false;
});

pub fn cycle_archive_id(cycle: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("cycle_archive:{cycle}").as_bytes())
}

// Something a person keeps at hand, private to them: `kind` (`FAVORITE_*`) says what
// `target_id` names, and `label` is what it was called then, for when nothing newer is known.
// One row per person and target (id = `favorite_id`). The project given a place in a phone's bar
// is a row too, of kind `FAVORITE_BAR`, one per person (id = `favorite_bar_id`).
entity!(Favorite, Favorite, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; kind: i64, None, false;
    target_id: Uuid, None, false; label: String, None, false; created_at: i64, None, false;
});

// The branch a person (an agent, mostly) works on for an issue, with how far the work has got, as
// that person says (`WORKSPACE_*` in `workspace`). One row per issue and person, id =
// `issue_workspace_id(issue, user)`. Written only by the server's API; no local path is kept
// (TRK-208). Appended last, so builds without it never receive it.
entity!(IssueWorkspace, IssueWorkspace, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    user_id: Uuid, Some(K::User), true; branch: String, None, false; repo: String, None, false;
    status: i64, None, false; created_at: i64, None, false; updated_at: i64, None, false;
});

// What an issue's description said after a stretch of one person's edits (TRK-209); written by
// the server only, as markdown. At most `DESCRIPTION_VERSIONS_KEPT` per issue.
entity!(IssueDescriptionVersion, IssueDescriptionVersion, Lazy, GroupRule::Team("team_id"), {
    id: Uuid, None, false; team_id: Uuid, Some(K::Team), true; issue_id: Uuid, Some(K::Issue), true;
    author_id: Uuid, Some(K::User), false; text: String, None, false;
    created_at: i64, None, false; updated_at: i64, None, false;
});

/// How many versions of an issue's description are kept; the oldest go first.
pub const DESCRIPTION_VERSIONS_KEPT: usize = 50;

pub fn favorite_id(user: Uuid, target: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("favorite:{user}:{target}").as_bytes())
}

pub fn favorite_bar_id(user: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("favorite_bar:{user}").as_bytes())
}

/// The id a favorite of this kind and target has.
pub fn favorite_row_id(user: Uuid, kind: i64, target: Uuid) -> Uuid {
    if kind == FAVORITE_BAR {
        favorite_bar_id(user)
    } else {
        favorite_id(user, target)
    }
}

/// Sets activity ids apart from issue ids ("activity" in ASCII).
const ACTIVITY_MASK: u128 = 0x6163_7469_7669_7479;

/// Id of the activity row of `issue`. It is its own inverse (the issue of an activity row is
/// `issue_activity_id(row)`) and costs nothing, so lists can compute it while sorting.
pub const fn issue_activity_id(issue: Uuid) -> Uuid {
    Uuid::from_u128(issue.as_u128() ^ ACTIVITY_MASK)
}

// IssueRelation.kind: `issue_id` blocks / relates to / is a duplicate of `related_issue_id`.
pub const RELATION_BLOCKS: i64 = 0;
pub const RELATION_RELATED: i64 = 1;
pub const RELATION_DUPLICATE: i64 = 2;

/// Where the files uploaded to `issue` are stored: every attachment key starts with this.
pub fn attachment_key_prefix(ws: Uuid, issue: Uuid) -> String {
    format!("attachments/{ws}/{issue}/")
}

/// The issue a stored file of workspace `ws` was uploaded to, read from its key.
pub fn attachment_home(ws: Uuid, key: &str) -> Option<Uuid> {
    let rest = key.strip_prefix(&format!("attachments/{ws}/"))?;
    Uuid::parse_str(rest.split_once('/')?.0).ok()
}

pub fn team_estimate_id(team: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("team_estimate:{team}").as_bytes())
}
pub fn issue_milestone_id(issue: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("issue_milestone:{issue}").as_bytes())
}
pub fn cycle_rule_id(team: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("cycle_rule:{team}").as_bytes())
}
pub fn notification_state_id(notification: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("notification_state:{notification}").as_bytes())
}

// Whether a person follows an issue, as they chose it (TRK-194): `subscribed` true follows, false
// mutes an issue they would follow anyway (created, assigned). One row per person and issue, id =
// `issue_subscription_id(user, issue)`; no row means the implicit rule. Private to its person.
// Appended last, so builds without it never receive it.
entity!(IssueSubscription, IssueSubscription, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; issue_id: Uuid, Some(K::Issue), true;
    subscribed: bool, None, false; updated_at: i64, None, false;
});

pub fn issue_subscription_id(user: Uuid, issue: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("issue_subscription:{user}:{issue}").as_bytes())
}

// The companion a person chose to be shown as (TRK-270). One row per person and workspace, id =
// `user_avatar_id(user)`; without one, `default_avatar` shows. Its colour is `User.color`. Seen by
// the whole workspace, written by its person alone. Appended last, so builds without it never
// receive it.
entity!(UserAvatar, UserAvatar, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; character: String, None, false;
    face: String, None, false;
});

pub fn user_avatar_id(user: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("user_avatar:{user}").as_bytes())
}

// The symbol a project shows (TRK-270). One row per project, id = `project_icon_id(project)`;
// without one, `default_project_icon` shows. Its colour is `Project.color`.
entity!(ProjectIcon, ProjectIcon, Instant, GroupRule::Workspace, {
    id: Uuid, None, false; project_id: Uuid, Some(K::Project), true; icon: String, None, false;
});

pub fn project_icon_id(project: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("project_icon:{project}").as_bytes())
}

// Someone a person blocked (TRK-283): what the blocked one writes is hidden from them, and notifies
// them of nothing. One row per pair, id = `user_block_id(user, blocked)`. Private to the person who
// blocked, so the blocked one is not told. Appended last, so builds without it never receive it.
entity!(UserBlock, UserBlock, Instant, GroupRule::User("user_id"), {
    id: Uuid, None, false; user_id: Uuid, Some(K::User), true; blocked_id: Uuid, Some(K::User), true;
    created_at: i64, None, false;
});

pub fn user_block_id(user: Uuid, blocked: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("user_block:{user}:{blocked}").as_bytes())
}

pub const ALL_METAS: [&ModelMeta; 59] = [
    &Workspace::META,
    &Team::META,
    &User::META,
    &Membership::META,
    &WorkflowState::META,
    &Issue::META,
    &IssueRelation::META,
    &Label::META,
    &Project::META,
    &Cycle::META,
    &Comment::META,
    &IssueHistory::META,
    &Notification::META,
    &View::META,
    &Attachment::META,
    &Milestone::META,
    &ProjectUpdate::META,
    &IssueMilestone::META,
    &ProjectMember::META,
    &ProjectTeam::META,
    &CycleRule::META,
    &NotificationState::META,
    &TeamEstimate::META,
    &Reaction::META,
    &IssueTemplate::META,
    &Initiative::META,
    &InitiativeProject::META,
    &InitiativeUpdate::META,
    &GitLink::META,
    &IssueActivity::META,
    &TeamAutomation::META,
    &IssueTrash::META,
    &TeamTriage::META,
    &IssueTriage::META,
    &TeamDisplay::META,
    &ProjectPlan::META,
    &ProjectDependency::META,
    &RecurringIssue::META,
    &Reminder::META,
    &EmailPrefs::META,
    &Document::META,
    &DocumentVersion::META,
    &DocumentComment::META,
    &DocumentSubscription::META,
    &SavedDraft::META,
    &CycleAutoAdd::META,
    &CycleNote::META,
    &InitiativePlan::META,
    &Dashboard::META,
    &TeamProfile::META,
    &CycleArchive::META,
    &Favorite::META,
    &ExternalLink::META,
    &IssueWorkspace::META,
    &IssueDescriptionVersion::META,
    &IssueSubscription::META,
    &UserAvatar::META,
    &ProjectIcon::META,
    &UserBlock::META,
];

/// Hash of the full schema, computed at compile time. Clients and servers compare it in the handshake.
pub const SCHEMA_HASH: u64 = compute_schema_hash(&ALL_METAS);

pub fn meta(kind: ModelKind) -> &'static ModelMeta {
    ALL_METAS[kind as usize]
}

// Role levels used by Membership.role and authz.
pub const ROLE_GUEST: i64 = 0;
pub const ROLE_MEMBER: i64 = 1;
pub const ROLE_ADMIN: i64 = 2;
pub const ROLE_OWNER: i64 = 3;
// Notification.kind of a reminder the recipient asked for.
pub use rules::NOTIFICATION_REMINDER;
// Notification.kind for a change to a document one follows: `issue_id` then holds the
// document's id.
pub const NOTIFICATION_DOCUMENT: i64 = 7;
// User.kind
pub const USER_HUMAN: i64 = 0;
pub const USER_AGENT: i64 = 1;
// Notification.kind written by the server for reactions (grouped per recipient and target).
// 0..=3 are assignment, mention, status and comment; 4 and 5 are reserved by the desktop.
pub const NOTIFICATION_REACTION: i64 = 6;
// Favorite.kind
pub const FAVORITE_VIEW: i64 = 0;
pub const FAVORITE_PROJECT: i64 = 1;
pub const FAVORITE_INITIATIVE: i64 = 2;
pub const FAVORITE_CYCLE: i64 = 3;
pub const FAVORITE_ISSUE: i64 = 4;
pub const FAVORITE_TEAM: i64 = 5;
/// Not starred, but the project a phone's bar shows.
pub const FAVORITE_BAR: i64 = 6;
// TeamEstimate.scale
pub const ESTIMATE_FIBONACCI: i64 = 0;
pub const ESTIMATE_LINEAR: i64 = 1;
pub const ESTIMATE_TSHIRT: i64 = 2;
// WorkflowState.kind
pub const STATE_BACKLOG: i64 = 0;
pub const STATE_TODO: i64 = 1;
pub const STATE_STARTED: i64 = 2;
pub const STATE_DONE: i64 = 3;
pub const STATE_CANCELED: i64 = 4;
