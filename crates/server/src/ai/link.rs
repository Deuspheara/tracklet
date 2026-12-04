//! `link_pr_to_issue`: put a pull request on an issue, as the GitHub integration would, and
//! optionally comment on it; or a merge request of this server's GitLab, as the GitLab
//! integration would (an `ExternalLink` row, kept up to date by its reading), with no comment:
//! nothing is written at GitLab.
//!
//! Linking writes one row of ours and can be undone; a comment leaves Tracklet and cannot be
//! undone, so a person approves it unless the workspace lets agents link without approval. The
//! link never completes the issue, and it is pinned: an edit of the pull request's title does
//! not remove it.
//! Owns: `LinkPullRequest`, `NAME`. Tables: `pinned_git_links`, `external_effects`.
//! Not allowed: writing without the person's right to change the issue, or without the
//! engine checking that nothing changed since the call was shown.
use super::read::{self, Found, PULL_REQUEST_DOC, PullRef, auth, unavailable};
use crate::state::AppState;
use async_trait::async_trait;
use connectors::{EffectKey, ProviderOp};
use model::*;
use protocol::{Op, ServerMsg};
use serde::{Deserialize, Serialize};
use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use sync_server::{CHANGED_SINCE, EngineError, Expect, Store, testkit::system_ctx, transaction};
use tools::{ActingContext, Effect, Outcome, Preview, Target, Tool, ToolError, ToolSpec, UndoKind};
use uuid::Uuid;

/// What agents call the tool.
pub(super) const NAME: &str = "link_pr_to_issue";
/// Longest comment an agent may post.
const MAX_COMMENT: usize = 4_000;
/// How a link made through an agent says so in the issue's activity.
const THROUGH: &str = "(through an agent)";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    issue: String,
    pull_request: String,
    #[serde(default)]
    comment: Option<String>,
}

impl Input {
    fn comment(&self) -> Option<&str> {
        self.comment.as_deref().filter(|c| !c.trim().is_empty())
    }
}

/// What undoing a link needs.
#[derive(Serialize, Deserialize)]
struct Undo {
    link: Uuid,
    /// The link's fields before; `None`: there was no link.
    before: Option<Fields>,
    /// The fields written.
    after: String,
    /// An `ExternalLink` row (GitLab), not a `GitLink`.
    #[serde(default)]
    external: bool,
}

fn link_model(external: bool) -> ModelKind {
    if external {
        ModelKind::ExternalLink
    } else {
        ModelKind::GitLink
    }
}

pub(super) struct LinkPullRequest {
    st: AppState,
    spec: ToolSpec,
}

/// A row's fields as a version: equal rows, equal versions.
fn version(fields: &Fields) -> String {
    let bytes = serde_json::to_vec(fields).unwrap_or_default();
    Sha256::digest(&bytes)
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn target(kind: &str, id: impl ToString, version: Option<String>) -> Target {
    Target {
        kind: kind.into(),
        id: id.to_string(),
        version,
    }
}

/// The parts of a pull request an approval is about: not when it was last touched, which a
/// comment changes.
fn pull_version(found: &Found) -> String {
    let p = &found.pull;
    let text = format!("{}\n{}\n{}\n{}", p.title, p.branch, p.state, p.from_fork);
    Sha256::digest(text.as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The parts of an issue an approval is about: which issue it is, as named to the person. Its
/// status, assignee or text moving on while the call waits changes nothing about the link.
fn issue_version(issue: &Row) -> String {
    let named: Fields = ["team_id", "title"]
        .into_iter()
        .filter_map(|k| Some((k.to_string(), issue.fields.get(k)?.clone())))
        .collect();
    version(&named)
}

/// Everything a call is decided on, read together.
struct Reading {
    input: Input,
    issue: Row,
    identifier: String,
    found: Found,
    source: Uuid,
    link: Option<Row>,
}

/// Where the integration of the request's forge keeps it: GitHub's are `GitLink` rows, GitLab's
/// `ExternalLink` rows of their own sources, as `github::plan` writes them.
fn source_of(ws: Uuid, found: &Found) -> Uuid {
    let key = found.pull.number.to_string();
    if found.named.gitlab {
        external_source_id(ws, "gitlab", &found.repo, GIT_PULL_REQUEST, &key)
    } else {
        git_source_id(ws, &found.repo, GIT_PULL_REQUEST, &key)
    }
}

fn link_id_of(external: bool, issue: Uuid, source: Uuid) -> Uuid {
    if external {
        external_link_id(issue, source)
    } else {
        git_link_id(issue, source)
    }
}

impl Reading {
    fn external(&self) -> bool {
        self.found.named.gitlab
    }

    fn model(&self) -> ModelKind {
        link_model(self.external())
    }

    fn link_id(&self) -> Uuid {
        link_id_of(self.external(), self.issue.id, self.source)
    }

    fn label(&self) -> String {
        format!(
            "{} {} {THROUGH}",
            self.found.named.noun(),
            self.found.name()
        )
    }

    /// The fields of `link` as its row keeps them.
    fn fields(&self, link: &GitLink) -> Fields {
        let mut fields = link.to_fields();
        if self.external() {
            fields.insert("provider".into(), Value::Str("gitlab".into()));
        }
        fields
    }

    /// The link row as it should be; `now` for a new one. `None` for an issue without a team.
    fn wanted(&self, now: i64) -> Option<GitLink> {
        let p = &self.found.pull;
        let team = self.issue.id_field("team_id")?;
        let old = self.link.as_ref();
        Some(GitLink {
            id: self.link_id(),
            team_id: team,
            issue_id: self.issue.id,
            source_id: self.source,
            kind: GIT_PULL_REQUEST,
            repo: self.found.repo.clone(),
            number: p.number,
            reference: p.branch.clone(),
            title: p.title.clone(),
            url: p.url(),
            state: p.state,
            // A link someone asked for never completes the issue by itself; one the
            // integration made keeps what it was.
            closing: old.is_some_and(|l| l.get("closing") == Some(&Value::Bool(true))),
            created_at: old.map_or(now, |l| l.int("created_at")),
            source_updated_at: p.updated_at,
        })
    }

    fn targets(&self) -> Vec<Target> {
        vec![
            target("issue", self.issue.id, Some(issue_version(&self.issue))),
            target(
                "git_link",
                self.link_id(),
                self.link.as_ref().map(|l| version(&l.fields)),
            ),
            target(
                "pull_request",
                self.found.name(),
                Some(pull_version(&self.found)),
            ),
        ]
    }
}

impl LinkPullRequest {
    pub(super) fn new(st: &AppState) -> Self {
        Self {
            st: st.clone(),
            spec: ToolSpec {
                name: NAME,
                description: "Link a pull request of a connected GitHub repository, or a merge \
                              request of a connected GitLab project, to an issue. Give `comment` \
                              only when the person asked for a comment on the pull request \
                              (GitHub only): it cannot be undone, and a person may have to \
                              approve it.",
                input: json!({
                    "type": "object",
                    "properties": {
                        "issue": {"type": "string", "description": "The identifier, such as ENG-12"},
                        "pull_request": {
                            "type": "string",
                            "description": PULL_REQUEST_DOC
                        },
                        "comment": {
                            "type": "string",
                            "description": "A comment to post on the pull request (GitHub only)"
                        }
                    },
                    "required": ["issue", "pull_request"],
                    "additionalProperties": false
                }),
                strict: true,
                undo: UndoKind::Inverse,
            },
        }
    }

    /// May the person change the issue?
    async fn allowed(&self, ctx: &ActingContext, issue: Uuid) -> Result<(), ToolError> {
        self.st
            .engine
            .check_update(&auth(ctx), ModelKind::Issue, issue)
            .await
            .map(|_| ())
            .map_err(|e| match e {
                EngineError::Denied(d) => ToolError::Forbidden(d.to_string()),
                EngineError::BadRequest(m) => ToolError::Invalid(m),
                e => unavailable(e),
            })
    }

    async fn row(&self, ws: Uuid, model: ModelKind, id: Uuid) -> Result<Option<Row>, ToolError> {
        self.st.store.get(ws, model, id).await.map_err(unavailable)
    }

    async fn read(&self, ctx: &ActingContext, value: &J) -> Result<Reading, ToolError> {
        let input: Input = read::input(value)?;
        if input.comment().is_some_and(|c| c.len() > MAX_COMMENT) {
            return Err(ToolError::Invalid("the comment is too long".into()));
        }
        let named = PullRef::named(&self.st, &input.pull_request)?;
        if named.gitlab && input.comment().is_some() {
            // Nothing is written at GitLab: the connection may only read.
            return Err(ToolError::Invalid(
                "comments are posted on GitHub pull requests only: link without `comment`".into(),
            ));
        }
        let (seen, identifier) = read::issue(&self.st, ctx, &input.issue).await?;
        self.allowed(ctx, seen.id).await?;
        // As stored, which is what the engine compares with.
        let issue = self
            .row(ctx.workspace, ModelKind::Issue, seen.id)
            .await?
            .ok_or_else(|| ToolError::Invalid(format!("there is no issue {identifier}")))?;
        let found = read::pull(&self.st, ctx, &named).await?;
        let source = source_of(ctx.workspace, &found);
        let link = self
            .row(
                ctx.workspace,
                link_model(named.gitlab),
                link_id_of(named.gitlab, issue.id, source),
            )
            .await?;
        Ok(Reading {
            input,
            issue,
            identifier,
            found,
            source,
            link,
        })
    }

    async fn write(
        &self,
        ctx: &ActingContext,
        tx_id: Uuid,
        ops: Vec<Op>,
        expect: Vec<Expect>,
    ) -> Result<(), ToolError> {
        let system = system_ctx(ctx.workspace, ctx.on_behalf_of);
        let mut tx = transaction(ops);
        tx.tx_id = tx_id;
        match self
            .st
            .engine
            .mutate_expecting(&system, tx, expect)
            .await
            .map_err(unavailable)?
        {
            ServerMsg::Ack { .. } => Ok(()),
            ServerMsg::Nack { error, .. } if error == CHANGED_SINCE => {
                Err(ToolError::TargetChanged("the issue or its link".into()))
            }
            ServerMsg::Nack { error, .. } => Err(ToolError::Invalid(error)),
            other => Err(unavailable(format!("unexpected reply {other:?}"))),
        }
    }

    /// Link the pull request, unless this call already did.
    async fn link(
        &self,
        ctx: &ActingContext,
        read: &Reading,
        expected: &[Target],
    ) -> Result<Option<Undo>, ToolError> {
        let history_id = Uuid::new_v5(&ctx.call, b"history");
        // What this call replaces, noted before it writes.
        let intent = format!("link/{}", ctx.call);
        if self
            .row(ctx.workspace, ModelKind::IssueHistory, history_id)
            .await?
            .is_some()
        {
            // Written before the last attempt stopped.
            let noted = sqlx::query_scalar!(
                "SELECT receipt FROM external_effects WHERE key = $1",
                intent
            )
            .fetch_optional(&self.st.pg)
            .await
            .map_err(unavailable)?
            .flatten();
            let before = noted.and_then(|n| serde_json::from_value(n).ok());
            let now = read.link.as_ref().map(|l| version(&l.fields));
            return Ok(before.zip(now).map(|(before, after)| Undo {
                link: read.link_id(),
                before,
                after,
                external: read.external(),
            }));
        }
        for shown in expected.iter().filter(|t| t.kind != "pull_request") {
            let now = read.targets();
            if !now.contains(shown) {
                return Err(ToolError::TargetChanged(format!("the {}", shown.kind)));
            }
        }
        let now = self.st.engine.clock.now_ms();
        let wanted = read
            .wanted(now)
            .ok_or_else(|| ToolError::Invalid("the issue has no team".into()))?;
        let model = read.model();
        let mut fields = read.fields(&wanted);
        let before = read.link.as_ref().map(|l| l.fields.clone());
        let op = match &before {
            None => Some(Op::Insert {
                model,
                id: wanted.id,
                fields: fields.clone(),
            }),
            Some(old) => {
                fields.retain(|k, v| old.get(k) != Some(v));
                (!fields.is_empty()).then(|| Op::Update {
                    model,
                    id: wanted.id,
                    fields: fields.clone(),
                })
            }
        };
        // Already linked exactly so: nothing to write, nothing to undo.
        let Some(op) = op else {
            self.pin(ctx.workspace, wanted.id).await?;
            return Ok(None);
        };
        let entry = IssueHistory {
            id: history_id,
            team_id: wanted.team_id,
            issue_id: read.issue.id,
            actor_id: ctx.on_behalf_of,
            field: if read.external() {
                EXTERNAL_HISTORY_FIELD
            } else {
                GIT_HISTORY_FIELD
            }
            .into(),
            from_value: Some("linked".into()),
            to_value: Some(read.label()),
            created_at: now,
        };
        let history = Op::Insert {
            model: ModelKind::IssueHistory,
            id: history_id,
            fields: entry.to_fields(),
        };
        let expect = vec![
            Expect {
                model: ModelKind::Issue,
                id: read.issue.id,
                fields: Some(read.issue.fields.clone()),
            },
            Expect {
                model,
                id: wanted.id,
                fields: before.clone(),
            },
        ];
        sqlx::query!(
            "INSERT INTO external_effects (key, connection_id, receipt) VALUES ($1, $2, $3)
             ON CONFLICT (key) DO UPDATE SET receipt = $3",
            intent,
            read.found.connection,
            json!(before)
        )
        .execute(&self.st.pg)
        .await
        .map_err(unavailable)?;
        // Pinned first: an edit arriving between the two writes must not remove the link.
        self.pin(ctx.workspace, wanted.id).await?;
        self.write(
            ctx,
            Uuid::new_v5(&ctx.call, b"link"),
            vec![op, history],
            expect,
        )
        .await?;
        let written = self
            .row(ctx.workspace, model, wanted.id)
            .await?
            .ok_or_else(|| unavailable("the link is not there"))?;
        Ok(Some(Undo {
            link: wanted.id,
            before,
            after: version(&written.fields),
            external: read.external(),
        }))
    }

    async fn pin(&self, ws: Uuid, link: Uuid) -> Result<(), ToolError> {
        sqlx::query!(
            "INSERT INTO pinned_git_links (workspace_id, link_id) VALUES ($1, $2)
             ON CONFLICT DO NOTHING",
            ws,
            link
        )
        .execute(&self.st.pg)
        .await
        .map_err(unavailable)?;
        Ok(())
    }

    /// Post the comment once, whatever happens in between: reserved here, marked at GitHub.
    async fn comment(
        &self,
        ctx: &ActingContext,
        read: &Reading,
        body: &str,
        expected: &[Target],
    ) -> Result<String, ToolError> {
        if read.external() {
            return Err(ToolError::Invalid(
                "comments are posted on GitHub pull requests only".into(),
            ));
        }
        let key = format!("call/{}", ctx.call);
        let done = sqlx::query!("SELECT receipt FROM external_effects WHERE key = $1", key)
            .fetch_optional(&self.st.pg)
            .await
            .map_err(unavailable)?;
        if let Some(url) = done
            .as_ref()
            .and_then(|r| r.receipt.as_ref())
            .and_then(|r| r["url"].as_str())
        {
            return Ok(url.to_string());
        }
        if done.is_none() {
            // The version is read just before writing; a change in this short moment cannot be
            // caught at GitHub, as the approval says.
            let shown = expected.iter().find(|t| t.kind == "pull_request");
            if shown.is_some_and(|t| t.version.as_deref() != Some(&pull_version(&read.found))) {
                return Err(ToolError::TargetChanged("the pull request".into()));
            }
            sqlx::query!(
                "INSERT INTO external_effects (key, connection_id) VALUES ($1, $2)
                 ON CONFLICT (key) DO NOTHING",
                key,
                read.found.connection
            )
            .execute(&self.st.pg)
            .await
            .map_err(unavailable)?;
        }
        let github = self
            .st
            .integrations
            .github()
            .write
            .clone()
            .ok_or_else(|| unavailable("no GitHub App"))?;
        let op = ProviderOp::Comment {
            repo: read.found.repo.clone(),
            number: read.found.pull.number,
            body: body.to_string(),
        };
        let receipt = github
            .write(&read.found.provider, &op, &EffectKey(key.clone()))
            .await
            .map_err(|e| match e {
                connectors::ConnectorError::Invalid(m) => ToolError::Invalid(m),
                connectors::ConnectorError::Refused(m) => ToolError::Forbidden(m),
                e => unavailable(e),
            })?;
        sqlx::query!(
            "UPDATE external_effects SET receipt = $2, completed_at = now() WHERE key = $1",
            key,
            json!({ "id": receipt.id, "url": receipt.url })
        )
        .execute(&self.st.pg)
        .await
        .map_err(unavailable)?;
        Ok(receipt.url)
    }
}

#[async_trait]
impl Tool for LinkPullRequest {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    async fn preview(&self, ctx: &ActingContext, value: &J) -> Result<Preview, ToolError> {
        let read = self.read(ctx, value).await?;
        let pull = &read.found.pull;
        let linked = read.link.is_some();
        let mut summary = format!(
            "{} {} {} “{}” ({}) to {} “{}”.",
            if linked {
                "Refresh the link of"
            } else {
                "Link"
            },
            read.found.named.noun(),
            read.found.name(),
            pull.title,
            read::state_word(pull.state),
            read.identifier,
            read.issue.str("title"),
        );
        let comment = read.input.comment();
        if let Some(comment) = comment {
            summary.push_str(&format!(
                "\nThen post this comment on the pull request, which cannot be undone:\n{comment}"
            ));
        }
        Ok(Preview {
            summary,
            effect: if comment.is_some() {
                Effect::External
            } else {
                Effect::Write
            },
            rows: 1,
            targets: read.targets(),
        })
    }

    async fn run(
        &self,
        ctx: &ActingContext,
        value: &J,
        expected: &[Target],
    ) -> Result<Outcome, ToolError> {
        let read = self.read(ctx, value).await?;
        let undo = self.link(ctx, &read, expected).await?;
        let comment = match read.input.comment() {
            Some(body) => Some(self.comment(ctx, &read, body, expected).await?),
            None => None,
        };
        Ok(Outcome {
            result: json!({
                "linked": read.identifier,
                "pull_request": read.found.name(),
                "url": read.found.pull.url(),
                "comment_url": comment,
            }),
            undo: undo.and_then(|u| serde_json::to_value(u).ok()),
        })
    }

    /// Put the link back as it was. The comment, if any, stays on GitHub.
    async fn undo(&self, ctx: &ActingContext, undo: &J) -> Result<(), ToolError> {
        let undo: Undo = serde_json::from_value(undo.clone())
            .map_err(|_| ToolError::Invalid("there is nothing to undo".into()))?;
        let model = link_model(undo.external);
        let Some(now) = self.row(ctx.workspace, model, undo.link).await? else {
            return Err(ToolError::TargetChanged("the link is gone already".into()));
        };
        let issue = now
            .id_field("issue_id")
            .ok_or_else(|| ToolError::Invalid("not a link".into()))?;
        self.allowed(ctx, issue).await?;
        if version(&now.fields) != undo.after {
            return Err(ToolError::TargetChanged("the link changed since".into()));
        }
        let op = match &undo.before {
            None => Op::Delete {
                model,
                id: undo.link,
            },
            Some(before) => Op::Update {
                model,
                id: undo.link,
                fields: before
                    .iter()
                    .filter(|(k, v)| now.fields.get(*k) != Some(v))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            },
        };
        let expect = vec![Expect {
            model,
            id: undo.link,
            fields: Some(now.fields.clone()),
        }];
        self.write(ctx, Uuid::new_v5(&ctx.call, b"undo"), vec![op], expect)
            .await?;
        if undo.before.is_none() {
            sqlx::query!(
                "DELETE FROM pinned_git_links WHERE workspace_id = $1 AND link_id = $2",
                ctx.workspace,
                undo.link
            )
            .execute(&self.st.pg)
            .await
            .map_err(unavailable)?;
        }
        Ok(())
    }
}
