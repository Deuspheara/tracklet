//! Applying a delivery: read the rows it concerns, plan, and write through the sync engine as
//! the GitHub actor, so every client sees the change like any other.
//!
//! Owns: `apply`, `Outcome`, `team_rules`. The caller holds the workspace's GitHub lock, so two
//! deliveries are never planned on the same rows.
//! Not allowed: deciding what changes (`plan`) or trusting the request (`webhook`).
use super::payload::{Event, Forge, PullRequest, Push};
use super::plan::{Board, Named, Plan, Rule};
use super::refs::{self, Mentions};
use crate::integrations::resources::teams_left_out;
use crate::{error::*, state::*};
use model::*;
use protocol::{Op, ServerMsg};
use std::collections::{HashMap, HashSet};
use sync_server::Store;
use sync_server::{testkit::system_ctx, transaction as tx};
use uuid::Uuid;

/// What a delivery did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Links that appeared.
    pub linked: usize,
    /// Statuses that moved.
    pub moved: usize,
    /// Transactions written: none when the rows already said all of it.
    pub written: usize,
}

impl Outcome {
    fn of(ops: &[Op]) -> Outcome {
        let count = |wanted: fn(&Op) -> bool| ops.iter().filter(|op| wanted(op)).count();
        Outcome {
            linked: count(|op| {
                matches!(
                    op,
                    Op::Insert {
                        model: ModelKind::GitLink | ModelKind::ExternalLink,
                        ..
                    }
                )
            }),
            moved: count(|op| {
                matches!(
                    op,
                    Op::Update {
                        model: ModelKind::Issue,
                        ..
                    }
                )
            }),
            written: 0,
        }
    }
}

/// The teams the integration is enabled for.
pub async fn team_rules(st: &AppState, ws: Uuid) -> ApiResult<HashMap<Uuid, Rule>> {
    let rows = sqlx::query!(
        "SELECT team_id, on_start, on_review, on_merge FROM github_team_rules
         WHERE workspace_id = $1 AND enabled",
        ws
    )
    .fetch_all(&st.pg)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let rule = Rule {
                on_start: r.on_start,
                on_review: r.on_review,
                on_merge: r.on_merge,
            };
            (r.team_id, rule)
        })
        .collect())
}

/// Reads rows once and hands them to the plan.
struct Reader<'a> {
    st: &'a AppState,
    board: Board,
    /// Team key (upper case) to team.
    keys: HashMap<String, Uuid>,
    /// Issue numbers of the teams already read.
    numbers: HashMap<Uuid, HashMap<i64, Row>>,
}

impl Reader<'_> {
    async fn rows(&self, model: ModelKind, field: &str, value: Uuid) -> ApiResult<Vec<Row>> {
        let ws = self.board.ws;
        Ok(self.st.store.by_index(ws, model, field, value).await?)
    }

    /// Take an issue of an enabled team onto the board, with its links and its team's statuses.
    async fn add(&mut self, issue: Row) -> ApiResult<()> {
        let Some(team) = issue.id_field("team_id") else {
            return Ok(());
        };
        if !self.board.rules.contains_key(&team) || self.board.issues.contains_key(&issue.id) {
            return Ok(());
        }
        if !self
            .board
            .states
            .values()
            .any(|s| s.id_field("team_id") == Some(team))
        {
            for s in self.rows(ModelKind::WorkflowState, "team_id", team).await? {
                self.board.states.insert(s.id, s);
            }
        }
        // Both kinds of links: a pull request on GitHub and a merge request on GitLab can both
        // be waited for.
        for model in [ModelKind::GitLink, ModelKind::ExternalLink] {
            for l in self.rows(model, "issue_id", issue.id).await? {
                self.board.links.insert(l.id, l);
            }
        }
        self.board.issues.insert(issue.id, issue);
        Ok(())
    }

    /// The issues `mentions` names that exist in enabled teams.
    async fn resolve(&mut self, mentions: Mentions) -> ApiResult<Named> {
        let mut named = Named::new();
        for ((key, number), closing) in mentions {
            let Some(&team) = self.keys.get(&key) else {
                continue;
            };
            if !self.numbers.contains_key(&team) {
                let issues = self.rows(ModelKind::Issue, "team_id", team).await?;
                let by_number = issues.into_iter().map(|r| (r.int("number"), r)).collect();
                self.numbers.insert(team, by_number);
            }
            if let Some(issue) = self.numbers[&team].get(&number).cloned() {
                named.insert(issue.id, closing);
                self.add(issue).await?;
            }
        }
        Ok(named)
    }

    /// The issues already linked to `source`, named again or not.
    async fn linked_to(&mut self, source: Uuid) -> ApiResult<()> {
        let mut links = self.rows(ModelKind::GitLink, "source_id", source).await?;
        links.extend(
            self.rows(ModelKind::ExternalLink, "source_id", source)
                .await?,
        );
        for link in links {
            let Some(issue) = link.id_field("issue_id") else {
                continue;
            };
            if let Some(row) = self
                .st
                .store
                .get(self.board.ws, ModelKind::Issue, issue)
                .await?
            {
                self.add(row).await?;
            }
        }
        Ok(())
    }

    fn known_keys(&self) -> HashSet<String> {
        self.keys.keys().cloned().collect()
    }
}

enum Work<'a> {
    Pull(&'a PullRequest, Named),
    Push(&'a Push, Option<Named>, Vec<(usize, Named)>),
}

/// Apply `event` to workspace `ws`.
/// `provider` is the connector the event came through: its teams' choices of repositories apply.
pub async fn apply(st: &AppState, ws: Uuid, provider: &str, event: &Event) -> ApiResult<Outcome> {
    let mut rules = team_rules(st, ws).await?;
    // Teams that chose their repositories hear only of those (ADR 0030); the rest hear of all.
    let repo = match event {
        Event::Pull(p) => Some(&p.repo),
        Event::Push(p) => Some(&p.repo),
        Event::Ping | Event::Ignored(_) => None,
    };
    if let Some(repo) = repo {
        let left_out = teams_left_out(&st.pg, ws, provider, repo).await?;
        rules.retain(|team, _| !left_out.contains(team));
    }
    if rules.is_empty() {
        return Ok(Outcome::default());
    }
    let mut keys = HashMap::new();
    for &team in rules.keys() {
        if let Some(t) = st.store.get(ws, ModelKind::Team, team).await? {
            keys.insert(t.str("key").to_ascii_uppercase(), team);
        }
    }
    let pinned = sqlx::query_scalar!(
        "SELECT link_id FROM pinned_git_links WHERE workspace_id = $1",
        ws
    )
    .fetch_all(&st.pg)
    .await?;
    let board = Board {
        ws,
        rules,
        pinned: pinned.into_iter().collect(),
        ..Board::default()
    };
    let mut r = Reader {
        st,
        board,
        keys,
        numbers: HashMap::new(),
    };
    let known = r.known_keys();
    let work = match event {
        Event::Pull(p) => {
            r.linked_to(Plan::pull_source(ws, p)).await?;
            let mentions = refs::pull_mentions(&p.branch, &p.title, &p.body, &known);
            let named = r.resolve(mentions).await?;
            Work::Pull(p, named)
        }
        Event::Push(p) => {
            let branch = if p.to_default {
                None
            } else {
                r.linked_to(Plan::branch_source(ws, p)).await?;
                Some(r.resolve(refs::branch_mentions(&p.branch, &known)).await?)
            };
            let mut commits = vec![];
            // One delivery acts on a bounded number of issues, however many commits it has.
            let mut room = refs::MAX_MENTIONS;
            for (i, c) in p.commits.iter().enumerate() {
                let mentions = refs::magic_mentions(&c.message, &known);
                let mentions: Mentions = mentions.into_iter().take(room).collect();
                if mentions.is_empty() {
                    continue;
                }
                room -= mentions.len();
                r.linked_to(Plan::commit_source(ws, p, c)).await?;
                commits.push((i, r.resolve(mentions).await?));
            }
            Work::Push(p, branch, commits)
        }
        Event::Ping | Event::Ignored(_) => return Ok(Outcome::default()),
    };
    let forge = match event {
        Event::Pull(p) => p.forge.clone(),
        Event::Push(p) => p.forge.clone(),
        Event::Ping | Event::Ignored(_) => Forge::GitHub,
    };
    let actor = connector_actor_id(ws, forge.provider());
    let mut plan = Plan::new(r.board, st.engine.clock.now_ms(), forge);
    match work {
        Work::Pull(p, named) => plan.pull(p, &named),
        Work::Push(p, branch, commits) => {
            if let Some(named) = branch {
                plan.branch(p, &named);
            }
            for (i, named) in commits {
                plan.commit(p, &p.commits[i], &named);
            }
        }
    }
    let ctx = system_ctx(ws, actor);
    let mut done = Outcome::default();
    for ops in std::mem::take(&mut plan.transactions) {
        let change = Outcome::of(&ops);
        match st.engine.mutate(&ctx, tx(ops)).await? {
            ServerMsg::Ack { .. } => {
                done.linked += change.linked;
                done.moved += change.moved;
                done.written += 1;
            }
            // Typically the issue was deleted between the read and the write.
            ServerMsg::Nack { error, .. } => {
                tracing::warn!(%ws, %error, "code link change refused")
            }
            other => return Err(ApiError::internal(format!("unexpected reply {other:?}"))),
        }
    }
    Ok(done)
}
