//! What some clauses need to know about an issue that is not on its row: its milestone,
//! relations, sub-issues, links, files, followers and whether it waits in triage.
//!
//! Read only when a filter or a grouping asks (`Facts::read`).
//! Owns: `Facts`, `Relations`.
use crate::web::workspace::Workspace;
use model::*;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub const LINK_GITHUB: u8 = 1;
pub const LINK_FILE: u8 = 2;

/// The kinds of relation an issue takes part in.
#[derive(Clone, Copy, Debug, Default)]
pub struct Relations(u8);

impl Relations {
    pub const BLOCKED: Relations = Relations(1);
    pub const BLOCKING: Relations = Relations(2);
    pub const RELATED: Relations = Relations(4);
    pub const DUPLICATE: Relations = Relations(8);

    pub fn contains(self, other: Relations) -> bool {
        self.0 & other.0 != 0
    }

    pub fn add(&mut self, other: Relations) {
        self.0 |= other.0;
    }
}

/// Where facts are read from: the rows one person may read.
pub trait Rows {
    fn rows(&self, model: ModelKind) -> impl Iterator<Item = &Row>;
    fn row(&self, model: ModelKind, id: Uuid) -> Option<&Row>;
    /// The reader's own rows of `model`.
    fn own(&self, model: ModelKind) -> impl Iterator<Item = &Row>;
}

impl Rows for Workspace {
    fn rows(&self, model: ModelKind) -> impl Iterator<Item = &Row> {
        Workspace::rows(self, model)
    }

    fn row(&self, model: ModelKind, id: Uuid) -> Option<&Row> {
        Workspace::row(self, model, id)
    }

    fn own(&self, model: ModelKind) -> impl Iterator<Item = &Row> {
        self.rows_of(model, "user_id", self.user_id())
    }
}

#[derive(Debug, Default)]
pub struct Facts {
    /// Milestone by issue.
    pub milestone: HashMap<Uuid, Uuid>,
    pub relations: HashMap<Uuid, Relations>,
    /// Issues that have sub-issues.
    pub parents: HashSet<Uuid>,
    pub links: HashMap<Uuid, u8>,
    /// Who commented, by issue.
    pub commenters: HashMap<Uuid, HashSet<Uuid>>,
    /// The issues the reader has been notified about.
    pub notified: HashSet<Uuid>,
    /// What the reader chose to follow (true) or mute (false), by issue (TRK-194). Private: no
    /// one else's choice is read.
    pub chosen: HashMap<Uuid, bool>,
    /// Issues in the triage queue of a team that has one.
    pub waiting: HashSet<Uuid>,
}

impl Facts {
    /// Whether `who` follows `issue` by having spoken in it or, for the reader, heard of it.
    pub fn follows(&self, who: Uuid, issue: Uuid, reader: Uuid) -> bool {
        self.commenters
            .get(&issue)
            .is_some_and(|c| c.contains(&who))
            || (who == reader && self.notified.contains(&issue))
    }

    /// Whether `who` follows `issue`, given whether they would by the implicit rule (made it,
    /// have it, spoke in it, heard of it): the reader's own choice, when they made one, decides.
    pub fn following(&self, who: Uuid, issue: Uuid, reader: Uuid, implicit: bool) -> bool {
        match (who == reader).then(|| self.chosen.get(&issue)).flatten() {
            Some(on) => *on,
            None => implicit,
        }
    }

    /// The triage queues alone, which every list needs.
    pub fn triage(ws: &impl Rows) -> Facts {
        let on: HashSet<Uuid> = ws
            .rows(ModelKind::TeamTriage)
            .filter(|t| t.get("enabled") == Some(&Value::Bool(true)))
            .filter_map(|t| t.id_field("team_id"))
            .collect();
        let waiting = ws
            .rows(ModelKind::IssueTriage)
            .filter(|t| t.id_field("team_id").is_some_and(|t| on.contains(&t)))
            .filter_map(|t| t.id_field("issue_id"))
            .collect();
        Facts {
            waiting,
            ..Facts::default()
        }
    }

    pub fn read(ws: &impl Rows) -> Facts {
        let is_deleted = |id| ws.row(ModelKind::IssueTrash, issue_trash_id(id)).is_some();
        let mut f = Facts::triage(ws);
        for r in ws.rows(ModelKind::IssueMilestone) {
            if let (Some(issue), Some(milestone)) =
                (r.id_field("issue_id"), r.id_field("milestone_id"))
            {
                f.milestone.insert(issue, milestone);
            }
        }
        for r in ws.rows(ModelKind::IssueRelation) {
            let (Some(a), Some(b)) = (r.id_field("issue_id"), r.id_field("related_issue_id"))
            else {
                continue;
            };
            if is_deleted(a) || is_deleted(b) {
                continue;
            }
            let (of_a, of_b) = match r.int("kind") {
                RELATION_BLOCKS => (Relations::BLOCKING, Some(Relations::BLOCKED)),
                RELATION_DUPLICATE => (Relations::DUPLICATE, None),
                _ => (Relations::RELATED, Some(Relations::RELATED)),
            };
            f.relations.entry(a).or_default().add(of_a);
            if let Some(of_b) = of_b {
                f.relations.entry(b).or_default().add(of_b);
            }
        }
        f.parents = ws
            .rows(ModelKind::Issue)
            .filter(|r| !is_deleted(r.id))
            .filter_map(|r| r.id_field("parent_id"))
            .collect();
        for (model, flag) in [
            (ModelKind::GitLink, LINK_GITHUB),
            // GitLab's merge requests count as pull requests.
            (ModelKind::ExternalLink, LINK_GITHUB),
            (ModelKind::Attachment, LINK_FILE),
        ] {
            for issue in ws.rows(model).filter_map(|r| r.id_field("issue_id")) {
                *f.links.entry(issue).or_default() |= flag;
            }
        }
        for r in ws.rows(ModelKind::Comment) {
            if let (Some(issue), Some(author)) = (r.id_field("issue_id"), r.id_field("author_id")) {
                f.commenters.entry(issue).or_default().insert(author);
            }
        }
        f.notified = ws
            .own(ModelKind::Notification)
            .filter_map(|r| r.id_field("issue_id"))
            .collect();
        f.chosen = ws
            .own(ModelKind::IssueSubscription)
            .filter_map(|r| {
                Some((
                    r.id_field("issue_id")?,
                    r.get("subscribed")? == &Value::Bool(true),
                ))
            })
            .collect();
        f
    }
}
