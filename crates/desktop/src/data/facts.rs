//! What some filters need to know about an issue that is not on its row: its milestone,
//! relations, sub-issues, links, files and followers.
//! Owns: `Facts`, `FactsIndex`, the `REL_*` / `LINK_*` flags. Entry points: `Facts::read` when
//! such a filter is in use (`Tracklet::refresh_filter_facts`), `Clause::test` (reads).
//! Not allowed: rendering or mutation.
use model::*;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock, RwLockReadGuard};
use sync_client::Pool;
use uuid::Uuid;

/// Relation flags of an issue.
pub const REL_BLOCKED: u8 = 1;
pub const REL_BLOCKING: u8 = 2;
pub const REL_RELATED: u8 = 4;
pub const REL_DUPLICATE: u8 = 8;
/// What is attached to an issue.
pub const LINK_GITHUB: u8 = 1;
pub const LINK_FILE: u8 = 2;

#[derive(Debug, Default)]
pub struct Facts {
    /// Milestone by issue.
    pub milestone: HashMap<Uuid, Uuid>,
    pub relations: HashMap<Uuid, u8>,
    /// Issues that have sub-issues.
    pub parents: HashSet<Uuid>,
    pub links: HashMap<Uuid, u8>,
    /// Who commented, by issue.
    pub commenters: HashMap<Uuid, HashSet<Uuid>>,
    /// The issues I follow (creator, assignee, notified, and my own choices).
    pub mine: HashSet<Uuid>,
    /// "ENG-1 Title" of the issues that have sub-issues, for grouping by parent.
    pub parent_titles: HashMap<Uuid, String>,
}

impl Facts {
    /// Everything in `pool`; `mine` is what I follow.
    pub fn read(pool: &Pool, mine: HashSet<Uuid>) -> Facts {
        let mut f = Facts {
            mine,
            ..Default::default()
        };
        let live = |id: Uuid| {
            pool.get(ModelKind::IssueTrash, issue_trash_id(id))
                .is_none()
        };
        for r in pool.all(ModelKind::IssueMilestone) {
            if let (Some(i), Some(m)) = (r.id_field("issue_id"), r.id_field("milestone_id")) {
                f.milestone.insert(i, m);
            }
        }
        for r in pool.all(ModelKind::IssueRelation) {
            let (Some(a), Some(b)) = (r.id_field("issue_id"), r.id_field("related_issue_id"))
            else {
                continue;
            };
            if !live(a) || !live(b) {
                continue;
            }
            let (of_a, of_b) = match r.int("kind") {
                RELATION_BLOCKS => (REL_BLOCKING, REL_BLOCKED),
                RELATION_DUPLICATE => (REL_DUPLICATE, 0),
                _ => (REL_RELATED, REL_RELATED),
            };
            *f.relations.entry(a).or_default() |= of_a;
            *f.relations.entry(b).or_default() |= of_b;
        }
        for r in pool.all(ModelKind::Issue) {
            if let Some(p) = r.id_field("parent_id")
                && live(r.id)
            {
                f.parents.insert(p);
            }
        }
        for &id in &f.parents {
            if let Some(r) = pool.get(ModelKind::Issue, id) {
                let team = r.id_field("team_id");
                let key = team.and_then(|t| pool.get(ModelKind::Team, t));
                let key = key.map_or("?", |t| t.str("key"));
                let title = format!("{key}-{} {}", r.int("number"), r.str("title"));
                f.parent_titles.insert(id, title);
            }
        }
        for (model, flag) in [
            (ModelKind::GitLink, LINK_GITHUB),
            // GitLab's merge requests count as pull requests.
            (ModelKind::ExternalLink, LINK_GITHUB),
            (ModelKind::Attachment, LINK_FILE),
        ] {
            for r in pool.all(model) {
                if let Some(i) = r.id_field("issue_id") {
                    *f.links.entry(i).or_default() |= flag;
                }
            }
        }
        for r in pool.all(ModelKind::Comment) {
            if let (Some(i), Some(who)) = (r.id_field("issue_id"), r.id_field("author_id")) {
                f.commenters.entry(i).or_default().insert(who);
            }
        }
        f
    }
}

/// The issues `me` follows without having chosen to: notified about, made or assigned.
pub fn implicit_subscriptions(pool: &Pool, me: Uuid) -> HashSet<Uuid> {
    pool.by_index(ModelKind::Notification, "user_id", me)
        .filter_map(|n| n.id_field("issue_id"))
        .chain(
            pool.all(ModelKind::Issue)
                .filter(|r| {
                    r.id_field("creator_id") == Some(me) || r.id_field("assignee_id") == Some(me)
                })
                .map(|r| r.id),
        )
        .collect()
}

/// `implicit` adjusted by the explicit choices in `choices`.
pub fn merge_overrides(
    mut implicit: HashSet<Uuid>,
    choices: &HashMap<Uuid, bool>,
) -> HashSet<Uuid> {
    for (id, on) in choices {
        if *on {
            implicit.insert(*id);
        } else {
            implicit.remove(id);
        }
    }
    implicit
}

/// What `me` chose to follow (true) or mute (false), by issue.
pub fn choices_of(pool: &Pool, me: Uuid) -> HashMap<Uuid, bool> {
    pool.by_index(ModelKind::IssueSubscription, "user_id", me)
        .filter_map(|r| {
            Some((
                r.id_field("issue_id")?,
                r.get("subscribed") == Some(&Value::Bool(true)),
            ))
        })
        .collect()
}

/// The facts the lookup tables share with whoever evaluates a filter. Empty until a filter that
/// needs them is in use.
#[derive(Clone, Debug, Default)]
pub struct FactsIndex(Arc<RwLock<Facts>>);

impl FactsIndex {
    pub fn set(&self, facts: Facts) {
        if let Ok(mut held) = self.0.write() {
            *held = facts;
        }
    }

    pub fn get(&self) -> Option<RwLockReadGuard<'_, Facts>> {
        self.0.read().ok()
    }
}
