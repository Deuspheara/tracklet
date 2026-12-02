//! The tools that only read: an issue, and a pull request of a connected repository.
//!
//! Owns: `GetIssue`, `GetPullRequest`, `issue`, `pull`, `PullRef`, `auth`.
//! Not allowed: writing.
use crate::api::{identifier, view};
use crate::state::AppState;
use async_trait::async_trait;
use connectors::{ConnectionRef, ConnectorError, Provider, Stream};
use model::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use sync_server::{AuthCtx, Scopes};
use tools::{ActingContext, Effect, Outcome, Preview, Tool, ToolError, ToolSpec, UndoKind};
use uuid::Uuid;

/// The person the call acts for, with no more than the caller was allowed.
pub(super) fn auth(ctx: &ActingContext) -> AuthCtx {
    AuthCtx {
        user_id: ctx.on_behalf_of,
        workspace_id: ctx.workspace,
        scopes: match (ctx.grant.read, ctx.grant.write) {
            (_, true) => Scopes::FULL,
            (true, false) => Scopes::READ_ONLY,
            (false, false) => Scopes::NONE,
        },
        system: false,
        token: None,
    }
}

pub(super) fn unavailable(e: impl std::fmt::Display) -> ToolError {
    tracing::warn!(error = %e, "a tool could not finish");
    ToolError::Unavailable("it could not be done just now".into())
}

/// The input as `T`, refusing unknown fields (`T` says so).
pub(super) fn input<T: for<'a> Deserialize<'a>>(value: &J) -> Result<T, ToolError> {
    T::deserialize(value).map_err(|e| ToolError::Invalid(format!("the input is not right: {e}")))
}

/// An issue the person can see, by identifier (`ENG-12`) or id, with its identifier.
pub(super) async fn issue(
    st: &AppState,
    ctx: &ActingContext,
    named: &str,
) -> Result<(Row, String), ToolError> {
    let acting = auth(ctx);
    let principal = st.engine.principal(&acting).await.map_err(unavailable)?;
    if principal.role.is_none() {
        return Err(ToolError::Forbidden(
            "not a member of this workspace".into(),
        ));
    }
    let seen = view(st, &acting).await.map_err(|e| unavailable(e.1))?;
    let id: Option<Uuid> = named.parse().ok();
    seen.of(ModelKind::Issue)
        .find(|row| Some(row.id) == id || identifier(&seen, row).eq_ignore_ascii_case(named))
        .map(|row| (row.clone(), identifier(&seen, row)))
        .ok_or_else(|| ToolError::Invalid(format!("there is no issue {named}")))
}

/// A pull request: `owner/name#12` or its address on GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PullRef {
    pub repo: String,
    pub number: i64,
}

impl PullRef {
    pub(super) fn parse(text: &str) -> Result<Self, ToolError> {
        let wrong = || ToolError::Invalid("name the pull request as owner/repository#12".into());
        let text = text.trim();
        let (repo, number) = match text.strip_prefix("https://github.com/") {
            Some(path) => path
                .trim_end_matches('/')
                .split_once("/pull/")
                .ok_or_else(wrong)?,
            None => text.split_once('#').ok_or_else(wrong)?,
        };
        let number: i64 = number.parse().map_err(|_| wrong())?;
        let part = |p: &str| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
        };
        match repo.split_once('/') {
            Some((owner, name)) if part(owner) && part(name) && number > 0 => Ok(PullRef {
                repo: repo.to_string(),
                number,
            }),
            _ => Err(wrong()),
        }
    }

    pub(super) fn name(&self) -> String {
        format!("{}#{}", self.repo, self.number)
    }
}

/// The connection of the workspace that reaches a repository, and GitHub's current answer about
/// the pull request.
pub(super) struct Found {
    pub connection: Uuid,
    pub provider: ConnectionRef,
    /// The repository as GitHub writes it.
    pub repo: String,
    pub pull: crate::github::payload::PullRequest,
}

/// The pull request as the person `ctx` acts for may see it: nothing is asked of GitHub, or
/// said about what the workspace reaches, before the workspace's rule lets them.
pub(super) async fn pull(
    st: &AppState,
    ctx: &ActingContext,
    named: &PullRef,
) -> Result<Found, ToolError> {
    super::access::pull_requests(st, &auth(ctx)).await?;
    let ws = ctx.workspace;
    let none = || {
        ToolError::Invalid(format!(
            "no GitHub connection of this workspace reaches {}",
            named.repo
        ))
    };
    let github = st.integrations.github().sync.clone().ok_or_else(none)?;
    let connections = sqlx::query!(
        r#"SELECT c.id, c.external_id,
                  (SELECT s.stream FROM connection_streams s
                   WHERE s.connection_id = c.id AND lower(s.stream) = lower($2)) AS "stream?"
           FROM connections c
           WHERE c.workspace_id = $1 AND c.provider = $3 AND c.revoked_at IS NULL
           ORDER BY c.created_at"#,
        ws,
        named.repo,
        Provider::Github.name()
    )
    .fetch_all(&st.pg)
    .await
    .map_err(unavailable)?;
    for c in connections {
        let provider = ConnectionRef {
            provider: Provider::Github,
            external_id: c.external_id,
        };
        // Not read yet: ask GitHub what the connection reaches.
        let repo = match c.stream {
            Some(repo) => repo,
            None => {
                let reached = github.streams(&provider).await.map_err(unavailable)?;
                match reached
                    .into_iter()
                    .find(|s| s.0.eq_ignore_ascii_case(&named.repo))
                {
                    Some(s) => s.0,
                    None => continue,
                }
            }
        };
        let item = match github
            .item(&provider, &Stream(repo.clone()), named.number)
            .await
        {
            Ok(item) => item,
            Err(ConnectorError::NotFound) => {
                return Err(ToolError::Invalid(format!(
                    "there is no pull request {}",
                    named.name()
                )));
            }
            Err(e) => return Err(unavailable(e)),
        };
        return match crate::github::payload::listed_pull(&repo, &item) {
            Ok(crate::github::payload::Event::Pull(pull)) => Ok(Found {
                connection: c.id,
                provider,
                repo,
                pull,
            }),
            _ => Err(ToolError::Invalid(
                "GitHub's answer could not be read".into(),
            )),
        };
    }
    Err(none())
}

pub(super) fn state_word(state: i64) -> &'static str {
    match state {
        GIT_DRAFT => "draft",
        GIT_MERGED => "merged",
        GIT_CLOSED => "closed",
        _ => "open",
    }
}

fn read_preview(summary: String) -> Preview {
    Preview {
        summary,
        effect: Effect::Read,
        rows: 0,
        targets: vec![],
    }
}

pub(super) struct GetIssue {
    st: AppState,
    spec: ToolSpec,
}

impl GetIssue {
    pub(super) fn new(st: &AppState) -> Self {
        Self {
            st: st.clone(),
            spec: ToolSpec {
                name: "get_issue",
                description: "Read one issue: title, status, description and the pull requests, \
                              branches and commits linked to it. Call it before changing anything \
                              about an issue.",
                input: json!({
                    "type": "object",
                    "properties": {
                        "issue": {"type": "string", "description": "The identifier, such as ENG-12"}
                    },
                    "required": ["issue"],
                    "additionalProperties": false
                }),
                strict: true,
                undo: UndoKind::None,
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IssueInput {
    issue: String,
}

#[async_trait]
impl Tool for GetIssue {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    async fn preview(&self, ctx: &ActingContext, value: &J) -> Result<Preview, ToolError> {
        let wanted: IssueInput = input(value)?;
        let (row, identifier) = issue(&self.st, ctx, &wanted.issue).await?;
        let mut preview = read_preview(format!("Read {identifier}"));
        // What was read: who may not see the issue is not shown what the run said of it.
        preview.targets = vec![tools::Target {
            kind: "issue".into(),
            id: row.id.to_string(),
            version: None,
        }];
        Ok(preview)
    }

    async fn run(
        &self,
        ctx: &ActingContext,
        value: &J,
        _: &[tools::Target],
    ) -> Result<Outcome, ToolError> {
        let wanted: IssueInput = input(value)?;
        let (row, identifier) = issue(&self.st, ctx, &wanted.issue).await?;
        let seen = view(&self.st, &auth(ctx))
            .await
            .map_err(|e| unavailable(e.1))?;
        let all = crate::api::issue_json(&seen, &row);
        let links: Vec<J> = seen
            .of(ModelKind::GitLink)
            .filter(|l| l.id_field("issue_id") == Some(row.id))
            .map(|l| {
                json!({
                    "repository": l.str("repo"), "number": l.int("number"),
                    "title": l.str("title"), "state": state_word(l.int("state")),
                    "url": l.str("url"),
                })
            })
            .collect();
        Ok(Outcome {
            result: json!({
                "identifier": identifier,
                "title": all["title"],
                "status": all["state"]["name"],
                "description": all["description"],
                "assignee": all["assignee"],
                "links": links,
            }),
            undo: None,
        })
    }

    async fn undo(&self, _: &ActingContext, _: &J) -> Result<(), ToolError> {
        Err(ToolError::Invalid("reading changed nothing".into()))
    }
}

pub(super) struct GetPullRequest {
    st: AppState,
    spec: ToolSpec,
}

impl GetPullRequest {
    pub(super) fn new(st: &AppState) -> Self {
        Self {
            st: st.clone(),
            spec: ToolSpec {
                name: "get_pull_request",
                description: "Read a pull request of a connected GitHub repository: title, \
                              description, branch and state.",
                input: json!({
                    "type": "object",
                    "properties": {
                        "pull_request": {
                            "type": "string",
                            "description": "owner/repository#number, or its address on GitHub"
                        }
                    },
                    "required": ["pull_request"],
                    "additionalProperties": false
                }),
                strict: true,
                undo: UndoKind::None,
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PullInput {
    pull_request: String,
}

/// Longest description handed to a model.
const MAX_BODY: usize = 8_000;

#[async_trait]
impl Tool for GetPullRequest {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    async fn preview(&self, ctx: &ActingContext, value: &J) -> Result<Preview, ToolError> {
        let wanted: PullInput = input(value)?;
        let named = PullRef::parse(&wanted.pull_request)?;
        super::access::pull_requests(&self.st, &auth(ctx)).await?;
        Ok(read_preview(format!("Read pull request {}", named.name())))
    }

    async fn run(
        &self,
        ctx: &ActingContext,
        value: &J,
        _: &[tools::Target],
    ) -> Result<Outcome, ToolError> {
        let wanted: PullInput = input(value)?;
        let found = pull(&self.st, ctx, &PullRef::parse(&wanted.pull_request)?).await?;
        let p = found.pull;
        Ok(Outcome {
            result: json!({
                "pull_request": format!("{}#{}", found.repo, p.number),
                "title": p.title,
                "description": p.body.chars().take(MAX_BODY).collect::<String>(),
                "branch": p.branch,
                "state": state_word(p.state),
                "from_fork": p.from_fork,
                "url": p.url(),
            }),
            undo: None,
        })
    }

    async fn undo(&self, _: &ActingContext, _: &J) -> Result<(), ToolError> {
        Err(ToolError::Invalid("reading changed nothing".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pull_requests_are_named_one_way_or_by_address() {
        let want = PullRef {
            repo: "Acme/app".into(),
            number: 12,
        };
        for text in ["Acme/app#12", " https://github.com/Acme/app/pull/12/ "] {
            assert_eq!(PullRef::parse(text).unwrap(), want, "{text}");
        }
        for bad in [
            "",
            "app#1",
            "a/b",
            "a/b#0",
            "a/b#-1",
            "a/../b#1",
            "a/b/c#1",
            "https://evil.test/a/b/pull/1",
            "https://github.com/a/b/issues/1",
        ] {
            assert!(PullRef::parse(bad).is_err(), "{bad}");
        }
    }
}
