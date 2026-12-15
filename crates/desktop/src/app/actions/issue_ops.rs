//! Whole-issue operations: insert from a draft, sub-issues and parenting, duplicate, delete, move to team.
//!
//! Owns: `IssueDraft`, `would_cycle`, `Tracklet::insert_issue`, `create_sub_issue`, `set_parent`,
//! `duplicate_issue`, `delete_issues`, `move_issue_to_team`, `set_estimate`, `set_due_date`.
//! Entry points: the menu / palette / detail call these; each is one undoable transaction.
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::data::{display_now_ms, is_trashed, live_issue};
use crate::i18n;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use uuid::Uuid;
use web_time::Instant;

/// Everything needed to insert one issue (the server assigns the number).
#[derive(Clone, Default)]
pub(crate) struct IssueDraft {
    pub team: Uuid,
    pub title: String,
    pub description: Vec<u8>,
    pub state: Option<Uuid>,
    pub priority: i64,
    pub assignee: Option<Uuid>,
    pub delegate: Option<Uuid>,
    pub labels: Vec<Uuid>,
    pub estimate: Option<i64>,
    pub due: Option<i64>,
    pub parent: Option<Uuid>,
    pub project: Option<Uuid>,
    pub cycle: Option<Uuid>,
}

/// True when making `parent` the parent of `child` would close a loop (`parents` maps child -> parent).
pub(crate) fn would_cycle(
    parents: &std::collections::HashMap<Uuid, Uuid>,
    child: Uuid,
    parent: Uuid,
) -> bool {
    let mut cur = Some(parent);
    let mut hops = 0;
    while let Some(c) = cur {
        if c == child || hops > 1000 {
            return true;
        }
        cur = parents.get(&c).copied();
        hops += 1;
    }
    false
}

impl Tracklet {
    /// `issue` when this device holds it: the server refuses new links to issues of teams
    /// the user cannot read.
    fn readable_issue(&self, issue: Option<Uuid>) -> Option<Uuid> {
        issue.filter(|i| {
            self.sync
                .read(|c| c.pool.get(ModelKind::Issue, *i).is_some())
        })
    }

    fn parent_map(&self) -> std::collections::HashMap<Uuid, Uuid> {
        self.sync.read(|c| {
            c.pool
                .all(ModelKind::Issue)
                .filter_map(|r| r.id_field("parent_id").map(|p| (r.id, p)))
                .collect()
        })
    }

    /// Build the insert op of `d` placed before the team's first issue (or at `key`).
    pub(crate) fn issue_insert_op(
        &mut self,
        d: &IssueDraft,
        key: Option<String>,
    ) -> Option<(Uuid, Op)> {
        let state = d.state.or_else(|| self.lookup.default_state(d.team))?;
        let sort_key = key.unwrap_or_else(|| {
            let first = self.sync.read(|core| {
                core.pool
                    .by_index(ModelKind::Issue, "team_id", d.team)
                    .map(|r| r.str("sort_key").to_string())
                    .min()
            });
            fracindex::between(None, first.as_deref())
        });
        let id = self.sync.with_core(|core| core.new_id());
        let issue = Issue {
            id,
            team_id: d.team,
            number: 0,
            title: d.title.clone(),
            description: LoroBytes(d.description.clone()),
            state_id: state,
            priority: d.priority,
            assignee_id: d.assignee,
            delegate_agent_id: d.delegate,
            label_ids: d.labels.clone(),
            estimate: d.estimate,
            due_date: d.due,
            parent_id: d.parent,
            project_id: d.project,
            cycle_id: d.cycle,
            sort_key,
            creator_id: self.me,
            created_at: now_ms(),
            archived_at: None,
        };
        Some((
            id,
            Op::Insert {
                model: ModelKind::Issue,
                id,
                fields: issue.to_fields(),
            },
        ))
    }

    /// Title-only child of `parent`, appended after its siblings and inheriting team and project.
    pub fn create_sub_issue(
        &mut self,
        parent: Uuid,
        title: &str,
        cx: &mut Context<Self>,
    ) -> Option<Uuid> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let (team, project, last) = self.sync.read(|c| {
            let p = c.pool.get(ModelKind::Issue, parent);
            let last = c
                .pool
                .by_index(ModelKind::Issue, "parent_id", parent)
                .map(|r| r.str("sort_key").to_string())
                .max();
            (
                p.and_then(|r| r.id_field("team_id")),
                p.and_then(|r| r.id_field("project_id")),
                last,
            )
        });
        let draft = IssueDraft {
            team: team?,
            title: title.to_string(),
            parent: Some(parent),
            project,
            ..Default::default()
        };
        let (id, op) =
            self.issue_insert_op(&draft, Some(fracindex::between(last.as_deref(), None)))?;
        self.mutate(vec![op], cx);
        Some(id)
    }

    /// Set (or with `None` clear: promote to top level) the parent of `ids`. Refuses loops.
    pub fn set_parent(&mut self, ids: &[Uuid], parent: Option<Uuid>, cx: &mut Context<Self>) {
        let map = self.parent_map();
        let ok: Vec<Uuid> = ids
            .iter()
            .copied()
            .filter(|i| parent.is_none_or(|p| !would_cycle(&map, *i, p)))
            .collect();
        if ok.len() < ids.len() {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_AN_ISSUE_CANNOT_BE_ITS_OWN).into(),
                Instant::now(),
            ));
        }
        if ok.is_empty() {
            cx.notify();
            return;
        }
        self.set_field(&ok, "parent_id", parent.map_or(Value::Null, Value::Id), cx);
    }

    /// A drop on the sub-issue list of `parent`: reorder a child, or adopt a foreign issue first.
    pub fn drop_on_sub_issue(
        &mut self,
        parent: Uuid,
        dropped: Uuid,
        before: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        let cur = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, dropped)
                .and_then(|r| r.id_field("parent_id"))
        });
        if cur != Some(parent) {
            self.set_parent(&[dropped], Some(parent), cx);
            // Rejected (loop): nothing to reorder.
            let adopted = self.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, dropped)
                    .and_then(|r| r.id_field("parent_id"))
            }) == Some(parent);
            if !adopted {
                return;
            }
        }
        self.reorder_sub_issue(dropped, before, cx);
    }

    /// Reorder `moved` among the children of its parent: place it before `before` (or last).
    pub fn reorder_sub_issue(&mut self, moved: Uuid, before: Option<Uuid>, cx: &mut Context<Self>) {
        if before == Some(moved) {
            return;
        }
        let key = self.sync.read(|c| {
            let parent = c.pool.get(ModelKind::Issue, moved)?.id_field("parent_id")?;
            let mut keys: Vec<(String, Uuid)> = c
                .pool
                .by_index(ModelKind::Issue, "parent_id", parent)
                .filter(|r| r.id != moved)
                .map(|r| (r.str("sort_key").to_string(), r.id))
                .collect();
            keys.sort();
            Some(
                match before.and_then(|b| keys.iter().position(|k| k.1 == b)) {
                    Some(ix) => fracindex::between(
                        ix.checked_sub(1).map(|p| keys[p].0.as_str()),
                        Some(keys[ix].0.as_str()),
                    ),
                    None => fracindex::between(keys.last().map(|k| k.0.as_str()), None),
                },
            )
        });
        if let Some(key) = key {
            self.set_field(&[moved], "sort_key", Value::Str(key), cx);
        }
    }

    /// Open the inline sub-issue composer of the detail pane and focus it.
    pub fn open_sub_composer(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.detail {
            d.sub_composing = true;
            crate::app::focus_input(&d.sub_input, window, cx);
            cx.notify();
        }
    }

    /// Close the composer and hand focus back to the pane.
    pub fn close_sub_composer(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.detail {
            d.sub_composing = false;
            d.sub_input.update(cx, |i, cx| i.set_text("", cx));
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Enter in the composer: create the child and stay open for the next title.
    pub fn submit_sub_issue(
        &mut self,
        title: &str,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &self.detail else { return };
        let (parent, input) = (d.id, d.sub_input.clone());
        if title.trim().is_empty() {
            return self.close_sub_composer(window, cx);
        }
        if self.create_sub_issue(parent, title, cx).is_some() {
            input.update(cx, |i, cx| i.set_text("", cx));
            crate::app::focus_input(&input, window, cx);
        }
    }

    /// Estimate points (`None` clears).
    pub fn set_estimate(&mut self, ids: &[Uuid], v: Option<i64>, cx: &mut Context<Self>) {
        self.set_field(ids, "estimate", v.map_or(Value::Null, Value::Int), cx);
    }

    /// Due date as a day number (`None` clears).
    pub fn set_due_date(&mut self, ids: &[Uuid], v: Option<i64>, cx: &mut Context<Self>) {
        self.set_field(ids, "due_date", v.map_or(Value::Null, Value::Int), cx);
    }

    /// Copy of `id` titled "Copy of ...", same team and properties, placed first. Returns the copy's id.
    pub fn duplicate_issue(&mut self, id: Uuid, cx: &mut Context<Self>) -> Option<Uuid> {
        let r = self
            .sync
            .read(|c| c.pool.get(ModelKind::Issue, id).cloned())?;
        let draft = IssueDraft {
            team: r.id_field("team_id")?,
            title: format!("Copy of {}", r.str("title")),
            description: match r.get("description") {
                Some(Value::Bytes(b)) => b.clone(),
                _ => vec![],
            },
            state: r.id_field("state_id"),
            priority: r.int("priority"),
            assignee: r.id_field("assignee_id"),
            delegate: r.id_field("delegate_agent_id"),
            labels: r.ids("label_ids").to_vec(),
            estimate: r.get("estimate").and_then(Value::as_int),
            due: r.get("due_date").and_then(Value::as_int),
            parent: self.readable_issue(r.id_field("parent_id")),
            project: r.id_field("project_id"),
            cycle: r.id_field("cycle_id"),
        };
        let (new_id, op) = self.issue_insert_op(&draft, None)?;
        let message = i18n::fill(
            i18n::t(i18n::MAC_APP_DUPLICATED),
            "ident",
            self.identifier_of(id),
        );
        self.mutate_with_undo_toast(vec![op], message, cx);
        Some(new_id)
    }

    /// Delete issues in one transaction: each is archived and marked as deleted, so it can be
    /// restored with everything on it (⌘Z, or the team's archive for `TRASH_DAYS` days).
    pub fn delete_issues(&mut self, ids: &[Uuid], cx: &mut Context<Self>) {
        let mut ops: Vec<Op> = vec![];
        self.sync.read(|c| {
            for id in ids {
                let Some(r) = live_issue(&c.pool, *id) else {
                    continue;
                };
                let Some(team) = r.id_field("team_id") else {
                    continue;
                };
                if r.get("archived_at").is_none_or(Value::is_null) {
                    ops.push(Op::Archive {
                        model: ModelKind::Issue,
                        id: *id,
                    });
                }
                let mark = IssueTrash {
                    id: issue_trash_id(*id),
                    team_id: team,
                    issue_id: *id,
                    deleted_at: display_now_ms(),
                };
                ops.push(Op::Insert {
                    model: ModelKind::IssueTrash,
                    id: mark.id,
                    fields: model::Entity::to_fields(&mark),
                });
            }
        });
        if ops.is_empty() {
            return;
        }
        self.multi.clear();
        let n = ids.len();
        let message = i18n::counted(
            n,
            i18n::MAC_APP_ISSUES_DELETED_ONE,
            i18n::MAC_APP_ISSUES_DELETED_OTHER,
        );
        self.begin_row_exit(ids, cx);
        self.mutate_with_undo_toast(ops, message, cx);
    }

    /// Archive or unarchive (`restore`) issues. Restoring also takes back a deletion.
    pub fn archive_issues(&mut self, ids: &[Uuid], restore: bool, cx: &mut Context<Self>) {
        let mut ops: Vec<Op> = vec![];
        self.sync.read(|c| {
            for &id in ids {
                let model = ModelKind::Issue;
                if !restore {
                    ops.push(Op::Archive { model, id });
                    continue;
                }
                if is_trashed(&c.pool, id) {
                    ops.push(Op::Delete {
                        model: ModelKind::IssueTrash,
                        id: issue_trash_id(id),
                    });
                }
                ops.push(Op::Unarchive { model, id });
            }
        });
        let n = ids.len();
        self.multi.clear();
        let (one, other) = if restore {
            (
                i18n::MAC_APP_ISSUES_RESTORED_ONE,
                i18n::MAC_APP_ISSUES_RESTORED_OTHER,
            )
        } else {
            (
                i18n::MAC_APP_ISSUES_ARCHIVED_ONE,
                i18n::MAC_APP_ISSUES_ARCHIVED_OTHER,
            )
        };
        let message = i18n::counted(n, one, other);
        if !restore {
            self.begin_row_exit(ids, cx);
        }
        self.mutate_with_undo_toast(ops, message, cx);
    }

    /// `team_id` never changes on the server, so a move is: insert the copy in the target team
    /// (new number), re-point children and relations, delete the original. One undo step.
    pub fn move_issue_to_team(
        &mut self,
        id: Uuid,
        team: Uuid,
        cx: &mut Context<Self>,
    ) -> Option<Uuid> {
        let r = self
            .sync
            .read(|c| c.pool.get(ModelKind::Issue, id).cloned())?;
        if r.id_field("team_id") == Some(team) {
            return None;
        }
        let old_kind = r
            .id_field("state_id")
            .and_then(|s| self.lookup.states.get(&s))
            .map_or(1, |s| s.kind);
        // Same kind of state in the target team, else its default.
        let state = self
            .lookup
            .states_by_team
            .get(&team)
            .into_iter()
            .flatten()
            .filter_map(|s| self.lookup.states.get(s))
            .find(|s| s.kind == old_kind)
            .map(|s| s.id)
            .or_else(|| self.lookup.default_state(team));
        // Team labels stay behind; workspace labels travel.
        let labels: Vec<Uuid> = self.sync.read(|c| {
            r.ids("label_ids")
                .iter()
                .copied()
                .filter(|l| {
                    c.pool
                        .get(ModelKind::Label, *l)
                        .is_some_and(|x| x.id_field("team_id").is_none())
                })
                .collect()
        });
        let draft = IssueDraft {
            team,
            title: r.str("title").to_string(),
            description: match r.get("description") {
                Some(Value::Bytes(b)) => b.clone(),
                _ => vec![],
            },
            state,
            priority: r.int("priority"),
            assignee: r.id_field("assignee_id"),
            delegate: r.id_field("delegate_agent_id"),
            labels,
            estimate: r.get("estimate").and_then(Value::as_int),
            due: r.get("due_date").and_then(Value::as_int),
            parent: self.readable_issue(r.id_field("parent_id")),
            project: r.id_field("project_id"),
            cycle: None,
        };
        let (new_id, ins) = self.issue_insert_op(&draft, None)?;
        let mut ops = vec![ins];
        self.sync.read(|c| {
            for ch in c.pool.by_index(ModelKind::Issue, "parent_id", id) {
                let mut f = Fields::new();
                f.insert("parent_id".into(), Value::Id(new_id));
                ops.push(Op::Update {
                    model: ModelKind::Issue,
                    id: ch.id,
                    fields: f,
                });
            }
        });
        let rels = self.relation_rows_for_move(id);
        for (rid, a, b, k) in rels {
            ops.push(Op::Delete {
                model: ModelKind::IssueRelation,
                id: rid,
            });
            let (na, nb) = (
                if a == id { new_id } else { a },
                if b == id { new_id } else { b },
            );
            let other = if a == id { b } else { a };
            if self.readable_issue(Some(other)).is_none() {
                continue;
            }
            let nid = self.sync.with_core(|c| c.new_id());
            // The relation's team is the blocker's / first issue's team.
            let rel_team = if na == new_id {
                team
            } else {
                self.sync
                    .read(|c| {
                        c.pool
                            .get(ModelKind::Issue, na)
                            .and_then(|x| x.id_field("team_id"))
                    })
                    .unwrap_or(team)
            };
            ops.push(Op::Insert {
                model: ModelKind::IssueRelation,
                id: nid,
                fields: IssueRelation {
                    id: nid,
                    team_id: rel_team,
                    issue_id: na,
                    related_issue_id: nb,
                    kind: k,
                }
                .to_fields(),
            });
        }
        ops.extend(self.move_reaction_ops(id, new_id, team));
        ops.push(Op::Delete {
            model: ModelKind::Issue,
            id,
        });
        let name = self
            .lookup
            .team(team)
            .map_or(String::new(), |t| t.name.clone());
        self.mutate_with_undo_toast(
            ops,
            i18n::fill(i18n::t(i18n::MAC_APP_MOVED), "name", name),
            cx,
        );
        Some(new_id)
    }
}

impl Tracklet {
    /// Run a whole-issue palette / shortcut command on the current targets.
    pub fn run_issue_cmd(
        &mut self,
        c: crate::app::IssueCmd,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        use crate::app::IssueCmd;
        let targets = self.targets();
        let Some(first) = targets.first().copied() else {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_SELECT_AN_ISSUE_FIRST).into(),
                Instant::now(),
            ));
            cx.notify();
            return;
        };
        match c {
            IssueCmd::Duplicate => {
                self.duplicate_issue(first, cx);
            }
            IssueCmd::Delete if !self.may_delete_issues(&targets) => {
                let why = i18n::t(i18n::MAC_APP_ONLY_THE_CREATOR_DELETES);
                self.toasts.push((why.into(), Instant::now()));
                cx.notify();
            }
            IssueCmd::Delete => {
                use crate::screens::filters::{Menu, MenuKind};
                self.open_menu(Menu::new(MenuKind::Confirm(targets)), window, cx);
            }
            IssueCmd::Unarchive => self.archive_issues(&targets, true, cx),
            IssueCmd::Subscribe => self.toggle_subscription(&targets, cx),
            IssueCmd::AddSubIssue => {
                if self.detail.as_ref().map(|d| d.id) != Some(first) {
                    self.open_detail(first, window, cx);
                }
                self.open_sub_composer(window, cx);
            }
            IssueCmd::RemoveParent => self.set_parent(&targets, None, cx),
            IssueCmd::Copy(what) => self.copy_issue_field(first, what, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn cycle_detects_self_and_descendants() {
        let parents: HashMap<Uuid, Uuid> = [(id(2), id(1)), (id(3), id(2))].into_iter().collect();
        assert!(would_cycle(&parents, id(1), id(1)), "own parent");
        assert!(would_cycle(&parents, id(1), id(3)), "descendant as parent");
        assert!(
            !would_cycle(&parents, id(3), id(1)),
            "ancestor as parent is fine"
        );
        assert!(!would_cycle(&parents, id(2), id(9)), "unrelated issue");
    }
}
