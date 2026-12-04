//! Data gathered once per frame for the issue detail: facts about the issue plus activity, sub-issues and attachments.
//!
//! Owns: `SubRow`, `Ev`, `Act`, `IssueData`, `IssueFacts`, `project_icon`.
//! Entry points: `Tracklet::issue_facts`.
//! Depends on: `data::Lookup`, `sync_client` pool.
use super::*;

/// Project glyph by position, same cycle as the list rows.
pub(crate) fn project_icon(l: &Lookup, id: Uuid) -> &'static str {
    let i = l.projects.iter().position(|p| p.id == id).unwrap_or(0);
    super::PROJECT_ICONS[i % super::PROJECT_ICONS.len()]
}

/// `SubRow` state.
pub(crate) struct SubRow {
    pub id: Uuid,
    pub key: String,
    pub kind: i64,
    pub color: Hsla,
    pub title: String,
    pub labels: Vec<(String, Hsla)>,
    pub assignee: Option<(String, bool)>,
}

/// `Ev` state.
pub(crate) struct Ev {
    pub actor: Uuid,
    pub name: String,
    pub lead: AnyElement,
    pub what: AnyElement,
}

/// `Act` state.
pub(crate) struct Act {
    pub at: i64,
    pub el: Option<AnyElement>,
    pub ev: Option<Ev>,
}

/// Pool rows of one issue, gathered under a single read.
pub(crate) struct IssueData {
    pub issue: Option<Row>,
    pub acts: Vec<Act>,
    pub subs: Vec<SubRow>,
    pub attachments: Vec<crate::attach::AttRow>,
    /// Reactions to the issue itself (those of comments go into their cards).
    pub reactions: Vec<crate::data::ReactionGroup>,
    pub first_at: Vec<i64>,
    /// Pull requests, branches and commits on GitHub that name the issue.
    pub links: Vec<super::git_links::GitRow>,
    /// The branch each person or agent works on (TRK-208).
    pub branches: Vec<super::git_links::BranchRow>,
}

/// Resolved facts about the open issue shared by the detail sections.
pub(crate) struct IssueFacts {
    pub id: Uuid,
    pub l: std::sync::Arc<Lookup>,
    pub issue: Row,
    pub st: Option<StateInfo>,
    pub assignee: Option<UserInfo>,
    pub delegate: Option<UserInfo>,
    pub creator: Option<UserInfo>,
    pub labels: Vec<LabelInfo>,
    pub project: Option<ProjectInfo>,
    pub cycle: Option<CycleInfo>,
    pub viewers: Vec<String>,
    /// Parent issue: (id, identifier, title).
    pub parent: Option<(Uuid, String, String)>,
}

impl Tracklet {
    /// Resolve state, people, labels, project, cycle and live viewers of `issue`.
    pub(crate) fn issue_facts(
        &self,
        id: Uuid,
        issue: Row,
        l: std::sync::Arc<Lookup>,
    ) -> IssueFacts {
        let me = self.me;
        let st = issue
            .id_field("state_id")
            .and_then(|s| l.states.get(&s))
            .cloned();
        let user = |k: &str| issue.id_field(k).and_then(|u| l.users.get(&u)).cloned();
        let assignee = user("assignee_id");
        let delegate = user("delegate_agent_id");
        let creator = user("creator_id");
        let labels: Vec<LabelInfo> = issue
            .ids("label_ids")
            .iter()
            .filter_map(|x| l.labels.get(x).cloned())
            .collect();
        let project = issue
            .id_field("project_id")
            .and_then(|p| l.projects.iter().find(|x| x.id == p))
            .cloned();
        let cycle = issue
            .id_field("cycle_id")
            .and_then(|p| l.cycles.iter().find(|x| x.id == p))
            .cloned();
        let viewers: Vec<String> = self
            .sync
            .presence_for(id)
            .into_iter()
            .filter(|p| p.user_id != me)
            .map(|p| {
                format!(
                    "{}{}",
                    l.user_name(p.user_id),
                    if p.typing { " (typing…)" } else { "" }
                )
            })
            .collect();
        let parent = issue.id_field("parent_id").and_then(|p| {
            self.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, p)
                    .map(|r| (p, l.identifier(r), r.str("title").to_string()))
            })
        });
        IssueFacts {
            id,
            parent,
            l,
            issue,
            st,
            assignee,
            delegate,
            creator,
            labels,
            project,
            cycle,
            viewers,
        }
    }
}
