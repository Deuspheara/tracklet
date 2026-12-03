//! What a delivery changes: link rows, their activity and status moves, decided from the rows in
//! hand.
//!
//! GitHub's links are `GitLink` rows; another forge's (GitLab) are `ExternalLink` rows with the
//! same fields and the same rules, written as that forge's actor (ADR 0031).
//!
//! Owns: `Rule`, `Board`, `Plan`. Invariants: only issues of teams with a rule are touched; a
//! status only moves forward, never out of done or canceled and never into canceled; a move
//! happens when a link appears or changes state, so a repeated delivery moves nothing; a pull
//! request from a fork moves nothing until it is merged.
//! Not allowed: IO (`apply` reads the rows and writes the transactions).
use super::payload::{Commit, Forge, PullRequest, Push};
use model::*;
use protocol::Op;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

/// Where a team's issues go. `None`: leave the status alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rule {
    /// A branch or commit appears, or a pull request is a draft.
    pub on_start: Option<Uuid>,
    /// A pull request is ready for review.
    pub on_review: Option<Uuid>,
    /// A closing pull request or commit reaches its target.
    pub on_merge: Option<Uuid>,
}

/// The rows a delivery is decided on.
#[derive(Default)]
pub struct Board {
    pub ws: Uuid,
    /// Enabled teams only.
    pub rules: HashMap<Uuid, Rule>,
    pub issues: HashMap<Uuid, Row>,
    pub states: HashMap<Uuid, Row>,
    /// Every link of every issue in `issues`.
    pub links: BTreeMap<Uuid, Row>,
    /// Links a person asked for: an edit that no longer names their issue leaves them.
    pub pinned: HashSet<Uuid>,
}

/// Issues a delivery names, each with whether merging may complete it.
pub type Named = BTreeMap<Uuid, bool>;

/// One branch, commit or pull request as the delivery shows it.
struct Seen {
    source: Uuid,
    kind: i64,
    repo: String,
    number: i64,
    reference: String,
    title: String,
    url: String,
    state: i64,
    updated_at: i64,
}

impl Seen {
    /// How activity names it.
    fn label(&self, forge: &Forge) -> String {
        match self.kind {
            GIT_PULL_REQUEST if *forge != Forge::GitHub => {
                format!("merge request {}!{}", self.repo, self.number)
            }
            GIT_PULL_REQUEST => format!("pull request {}#{}", self.repo, self.number),
            GIT_BRANCH => format!("branch {} in {}", self.reference, self.repo),
            _ => {
                let short: String = self.reference.chars().take(7).collect();
                format!("commit {short} in {}", self.repo)
            }
        }
    }
}

/// The transactions a delivery turns into, in order.
pub struct Plan {
    pub board: Board,
    pub transactions: Vec<Vec<Op>>,
    now: i64,
    /// Where the delivery came from: which model, ids and actor its links have.
    forge: Forge,
}

/// One link row to write.
struct LinkRow {
    id: Uuid,
    team: Uuid,
    fields: Fields,
}

/// The id of the source `repo`/`kind`/`key` of `forge` in workspace `ws`.
fn source_id(ws: Uuid, forge: &Forge, repo: &str, kind: i64, key: &str) -> Uuid {
    match forge {
        Forge::GitHub => git_source_id(ws, repo, kind, key),
        other => external_source_id(ws, other.provider(), repo, kind, key),
    }
}

fn update(model: ModelKind, id: Uuid, fields: Fields) -> Op {
    Op::Update { model, id, fields }
}

impl Plan {
    pub fn new(board: Board, now: i64, forge: Forge) -> Plan {
        Plan {
            board,
            transactions: vec![],
            now,
            forge,
        }
    }

    /// The source of a pull request in this workspace.
    pub fn pull_source(ws: Uuid, p: &PullRequest) -> Uuid {
        source_id(
            ws,
            &p.forge,
            &p.repo,
            GIT_PULL_REQUEST,
            &p.number.to_string(),
        )
    }
    pub fn branch_source(ws: Uuid, p: &Push) -> Uuid {
        source_id(ws, &p.forge, &p.repo, GIT_BRANCH, &p.branch)
    }
    pub fn commit_source(ws: Uuid, p: &Push, c: &Commit) -> Uuid {
        source_id(ws, &p.forge, &p.repo, GIT_COMMIT, &c.sha)
    }

    /// The model this forge's links are rows of.
    fn model(&self) -> ModelKind {
        match self.forge {
            Forge::GitHub => ModelKind::GitLink,
            _ => ModelKind::ExternalLink,
        }
    }

    /// The one link row between `issue` and `source`.
    fn link_id(&self, issue: Uuid, source: Uuid) -> Uuid {
        match self.forge {
            Forge::GitHub => git_link_id(issue, source),
            _ => external_link_id(issue, source),
        }
    }

    /// The rule of the team of `issue`, if the integration is enabled for it.
    fn rule(&self, issue: Uuid) -> Option<(Rule, Uuid)> {
        let team = self.board.issues.get(&issue)?.id_field("team_id")?;
        Some((*self.board.rules.get(&team)?, team))
    }

    fn row(&self, seen: &Seen, issue: Uuid, team: Uuid, closing: bool) -> LinkRow {
        let link = GitLink {
            id: self.link_id(issue, seen.source),
            team_id: team,
            issue_id: issue,
            source_id: seen.source,
            kind: seen.kind,
            repo: seen.repo.clone(),
            number: seen.number,
            reference: seen.reference.clone(),
            title: seen.title.clone(),
            url: seen.url.clone(),
            state: seen.state,
            closing,
            created_at: self.now,
            source_updated_at: seen.updated_at,
        };
        let mut fields = link.to_fields();
        if self.model() == ModelKind::ExternalLink {
            fields.insert(
                "provider".into(),
                Value::Str(self.forge.provider().to_string()),
            );
        }
        LinkRow {
            id: link.id,
            team,
            fields,
        }
    }

    /// Insert or update a link; returns the ops that do it (none when nothing differs).
    fn write(&mut self, link: LinkRow) -> Vec<Op> {
        let model = self.model();
        let mut fields = link.fields;
        let op = match self.board.links.get(&link.id) {
            None => Op::Insert {
                model,
                id: link.id,
                fields: fields.clone(),
            },
            Some(old) => {
                if let Some(v) = old.fields.get("created_at") {
                    fields.insert("created_at".into(), v.clone());
                }
                let changed: Fields = fields
                    .iter()
                    .filter(|(k, v)| old.fields.get(*k) != Some(v))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                if changed.is_empty() {
                    return vec![];
                }
                update(model, link.id, changed)
            }
        };
        let mut row = Row::new(model, link.id, fields);
        row.groups = vec![link.team];
        self.board.links.insert(link.id, row);
        vec![op]
    }

    fn history(&self, issue: Uuid, team: Uuid, event: &str, label: String) -> Op {
        let id = Uuid::now_v7();
        let entry = IssueHistory {
            id,
            team_id: team,
            issue_id: issue,
            actor_id: connector_actor_id(self.board.ws, self.forge.provider()),
            field: match self.forge {
                Forge::GitHub => GIT_HISTORY_FIELD,
                _ => EXTERNAL_HISTORY_FIELD,
            }
            .into(),
            from_value: Some(event.into()),
            to_value: Some(label),
            created_at: self.now,
        };
        Op::Insert {
            model: ModelKind::IssueHistory,
            id,
            fields: entry.to_fields(),
        }
    }

    /// The op moving `issue` forward to `target`, when that is allowed.
    fn advance(&mut self, issue: Uuid, target: Option<Uuid>) -> Option<Op> {
        let target = self.board.states.get(&target?)?;
        let row = self.board.issues.get(&issue)?;
        if row.get("archived_at").is_some_and(|v| !v.is_null())
            || target.id_field("team_id") != row.id_field("team_id")
            || target.int("kind") == STATE_CANCELED
        {
            return None;
        }
        let current = self.board.states.get(&row.id_field("state_id")?)?;
        let rank = |s: &Row| (s.int("kind"), s.str("position").to_string());
        if current.int("kind") >= STATE_DONE || rank(target) <= rank(current) {
            return None;
        }
        let fields: Fields = [("state_id".to_string(), Value::Id(target.id))].into();
        self.board
            .issues
            .get_mut(&issue)?
            .fields
            .extend(fields.clone());
        Some(update(ModelKind::Issue, issue, fields))
    }

    /// Links of `issue` to closing pull requests other than `except`.
    fn closing_pulls(&self, issue: Uuid, except: Uuid) -> impl Iterator<Item = &Row> {
        self.board.links.values().filter(move |l| {
            l.id != except
                && l.id_field("issue_id") == Some(issue)
                && l.int("kind") == GIT_PULL_REQUEST
                && l.get("closing") == Some(&Value::Bool(true))
        })
    }

    /// Whether another closing pull request of `issue` is still to be merged.
    fn waits(&self, issue: Uuid, except: Uuid) -> bool {
        self.closing_pulls(issue, except)
            .any(|l| matches!(l.int("state"), GIT_OPEN | GIT_DRAFT))
    }

    fn commit_transaction(&mut self, ops: Vec<Op>) {
        if !ops.is_empty() {
            self.transactions.push(ops);
        }
    }

    /// A pull request was opened, changed, merged or closed.
    pub fn pull(&mut self, p: &PullRequest, named: &Named) {
        let source = Self::pull_source(self.board.ws, p);
        let mut issues: Vec<Uuid> = named.keys().copied().collect();
        issues.extend(
            self.board
                .links
                .values()
                .filter(|l| l.id_field("source_id") == Some(source))
                .filter_map(|l| l.id_field("issue_id")),
        );
        issues.sort();
        issues.dedup();
        for issue in issues {
            let Some((rule, team)) = self.rule(issue) else {
                continue;
            };
            let id = self.link_id(issue, source);
            let old = self.board.links.get(&id).map(|l| {
                (
                    l.int("state"),
                    l.get("closing") == Some(&Value::Bool(true)),
                    l.int("source_updated_at"),
                )
            });
            if let Some((state, _, updated)) = old {
                // Late or replayed; and nothing un-merges a pull request.
                if p.updated_at < updated || (state == GIT_MERGED && p.state != GIT_MERGED) {
                    continue;
                }
                // The edit took the issue out of the title and description.
                if p.edited && !named.contains_key(&issue) && !self.board.pinned.contains(&id) {
                    self.board.links.remove(&id);
                    let model = self.model();
                    self.commit_transaction(vec![Op::Delete { model, id }]);
                    continue;
                }
            } else if !named.contains_key(&issue) {
                continue;
            }
            // An outsider's open pull request neither completes an issue nor holds it back.
            let untrusted = p.from_fork && p.state != GIT_MERGED;
            let closing = !untrusted
                && named
                    .get(&issue)
                    .copied()
                    .unwrap_or_else(|| old.is_some_and(|o| o.1));
            let seen = Seen {
                source,
                kind: GIT_PULL_REQUEST,
                repo: p.repo.clone(),
                number: p.number,
                reference: p.branch.clone(),
                title: p.title.clone(),
                url: p.url(),
                state: p.state,
                updated_at: p.updated_at,
            };
            let mut ops = self.write(self.row(&seen, issue, team, closing));
            let event = match old {
                None => Some("linked"),
                Some((state, ..)) if state != p.state => Some(match p.state {
                    GIT_DRAFT => "draft",
                    GIT_MERGED => "merged",
                    GIT_CLOSED => "closed",
                    _ if state == GIT_DRAFT => "ready",
                    _ => "reopened",
                }),
                Some(_) => None,
            };
            // A merged pull request may learn that it closes the issue after the fact.
            let now_closing = p.state == GIT_MERGED && closing && old.is_some_and(|o| !o.1);
            if let Some(event) = event {
                ops.push(self.history(issue, team, event, seen.label(&self.forge)));
            }
            if event.is_some() || now_closing {
                let target = match p.state {
                    GIT_MERGED => rule.on_merge.filter(|_| closing && !self.waits(issue, id)),
                    _ if p.from_fork => None,
                    GIT_DRAFT => rule.on_start,
                    GIT_OPEN => rule.on_review,
                    // The last unmerged one was dropped and another already landed.
                    _ => rule.on_merge.filter(|_| {
                        !self.waits(issue, id)
                            && self
                                .closing_pulls(issue, id)
                                .any(|l| l.int("state") == GIT_MERGED)
                    }),
                };
                ops.extend(self.advance(issue, target));
            }
            self.commit_transaction(ops);
        }
    }

    /// A branch that names issues was pushed.
    pub fn branch(&mut self, p: &Push, named: &Named) {
        let source = Self::branch_source(self.board.ws, p);
        for &issue in named.keys() {
            let Some((rule, team)) = self.rule(issue) else {
                continue;
            };
            if self.board.links.contains_key(&self.link_id(issue, source)) {
                continue;
            }
            let seen = Seen {
                source,
                kind: GIT_BRANCH,
                repo: p.repo.clone(),
                number: 0,
                reference: p.branch.clone(),
                title: p.branch.clone(),
                url: p.branch_url(),
                state: GIT_OPEN,
                updated_at: self.now,
            };
            let mut ops = self.write(self.row(&seen, issue, team, true));
            ops.push(self.history(issue, team, "linked", seen.label(&self.forge)));
            ops.extend(self.advance(issue, rule.on_start));
            self.commit_transaction(ops);
        }
    }

    /// A pushed commit whose message names issues with a magic word.
    pub fn commit(&mut self, p: &Push, c: &Commit, named: &Named) {
        let source = Self::commit_source(self.board.ws, p, c);
        let state = if p.to_default { GIT_MERGED } else { GIT_OPEN };
        for (&issue, &closing) in named {
            let Some((rule, team)) = self.rule(issue) else {
                continue;
            };
            let id = self.link_id(issue, source);
            let old = self.board.links.get(&id).map(|l| l.int("state"));
            if old.is_some_and(|s| s == GIT_MERGED || state == GIT_OPEN) {
                continue;
            }
            let title = c.title();
            let seen = Seen {
                source,
                kind: GIT_COMMIT,
                repo: p.repo.clone(),
                number: 0,
                reference: c.sha.clone(),
                title,
                url: p.commit_url(c),
                state,
                updated_at: self.now,
            };
            let mut ops = self.write(self.row(&seen, issue, team, closing));
            let event = if old.is_some() { "merged" } else { "linked" };
            ops.push(self.history(issue, team, event, seen.label(&self.forge)));
            let target = match state {
                GIT_MERGED => rule.on_merge.filter(|_| closing && !self.waits(issue, id)),
                _ => rule.on_start,
            };
            ops.extend(self.advance(issue, target));
            self.commit_transaction(ops);
        }
    }
}
