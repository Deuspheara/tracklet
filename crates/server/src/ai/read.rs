//! The tools that only read: an issue, and a pull request of a connected repository (GitHub) or
//! a merge request of a connected project (this server's GitLab).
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
    if !crate::authz::is_member(principal.role) {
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

/// A pull request, `owner/name#12` or its address on GitHub, or a merge request of this server's
/// GitLab, `group/sub/project!12` or its address there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PullRef {
    pub repo: String,
    pub number: i64,
    /// A GitLab merge request.
    pub gitlab: bool,
    /// The GitLab instance's host it was named on, when named by its address.
    pub host: Option<String>,
}

/// A path segment as GitHub and GitLab allow it.
fn path_part(p: &str) -> bool {
    !p.is_empty()
        && p != "."
        && p != ".."
        && p.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
}

/// GitLab's `group/sub/project`: two to twenty-one segments.
fn project_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    (2..=21).contains(&parts.len()) && path.len() <= 255 && parts.iter().all(|p| path_part(p))
}

/// The host of an instance's address.
fn host_of(base: &str) -> &str {
    base.strip_prefix("https://")
        .or_else(|| base.strip_prefix("http://"))
        .unwrap_or(base)
        .trim_end_matches('/')
}

/// The path of `text` on the instance `base`, by either scheme: links are written `https://`.
fn gitlab_path<'a>(text: &'a str, base: &str) -> Option<&'a str> {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))?;
    let rest = rest.strip_prefix(host_of(base))?;
    rest.strip_prefix('/')
}

impl PullRef {
    /// `text` as a pull or merge request, with this server's GitLab instances, if any.
    pub(super) fn named(st: &AppState, text: &str) -> Result<Self, ToolError> {
        let gitlab = st
            .cfg
            .gitlab
            .as_ref()
            .map(|g| g.instances())
            .unwrap_or_default();
        Self::parse(text, &gitlab)
    }

    /// `gitlab`: the addresses of this server's GitLab instances (`GITLAB_URL`, and
    /// `GITLAB_TOKEN_URL` when it is another); none without GitLab.
    pub(super) fn parse(text: &str, gitlab: &[&str]) -> Result<Self, ToolError> {
        let text = text.trim();
        // The address without what follows it.
        let bare = text.split(['?', '#']).next().unwrap_or_default();
        let looks_gitlab = bare.contains("/-/") || (!text.contains('#') && text.contains('!'));
        if looks_gitlab {
            if gitlab.is_empty() {
                return Err(ToolError::Invalid(
                    "GitLab is not connected on this server".into(),
                ));
            }
            return Self::gitlab(text, bare, gitlab);
        }
        let wrong = || ToolError::Invalid("name the pull request as owner/repository#12".into());
        let (repo, number) = match text.strip_prefix("https://github.com/") {
            Some(path) => path
                .trim_end_matches('/')
                .split_once("/pull/")
                .ok_or_else(wrong)?,
            None => text.split_once('#').ok_or_else(wrong)?,
        };
        let number: i64 = number.parse().map_err(|_| wrong())?;
        match repo.split_once('/') {
            Some((owner, name)) if path_part(owner) && path_part(name) && number > 0 => {
                Ok(PullRef {
                    repo: repo.to_string(),
                    number,
                    gitlab: false,
                    host: None,
                })
            }
            _ => Err(wrong()),
        }
    }

    /// `group/project!12`, or `{base}/group/project/-/merge_requests/12` (anything after the
    /// number, such as `/diffs`, is left out). Merge requests only: GitLab's issues are not
    /// linked.
    fn gitlab(text: &str, bare: &str, bases: &[&str]) -> Result<Self, ToolError> {
        let named = bases.join(" or ");
        let wrong = || {
            ToolError::Invalid(format!(
                "name the merge request as group/project!12 or by its address on {named}"
            ))
        };
        let mut host = None;
        let (repo, number) = if bare.starts_with("https://") || bare.starts_with("http://") {
            let (base, path) = bases
                .iter()
                .find_map(|b| Some((*b, gitlab_path(bare, b)?)))
                .ok_or_else(|| ToolError::Invalid(format!("this server's GitLab is {named}")))?;
            host = Some(host_of(base).to_string());
            let (repo, rest) = path.split_once("/-/").ok_or_else(wrong)?;
            let number = match rest.strip_prefix("merge_requests/") {
                Some(n) => n.split('/').next().unwrap_or_default(),
                None if rest.starts_with("issues/") || rest.starts_with("work_items/") => {
                    return Err(ToolError::Invalid(
                        "give a merge request (group/project!12): GitLab issues are not linked"
                            .into(),
                    ));
                }
                None => return Err(wrong()),
            };
            (repo, number)
        } else {
            text.rsplit_once('!').ok_or_else(wrong)?
        };
        let number: i64 = number.parse().map_err(|_| wrong())?;
        if !project_path(repo) || number <= 0 {
            return Err(wrong());
        }
        Ok(PullRef {
            repo: repo.to_string(),
            number,
            gitlab: true,
            host,
        })
    }

    pub(super) fn name(&self) -> String {
        let mark = if self.gitlab { '!' } else { '#' };
        format!("{}{mark}{}", self.repo, self.number)
    }

    /// "pull request" or "merge request".
    pub(super) fn noun(&self) -> &'static str {
        if self.gitlab {
            "merge request"
        } else {
            "pull request"
        }
    }

    fn provider(&self) -> Provider {
        if self.gitlab {
            Provider::Gitlab
        } else {
            Provider::Github
        }
    }
}

/// The connection of the workspace that reaches a repository, and the forge's current answer
/// about the pull or merge request.
pub(super) struct Found {
    pub connection: Uuid,
    pub provider: ConnectionRef,
    /// The repository or project as the forge writes it.
    pub repo: String,
    pub pull: crate::github::payload::PullRequest,
    pub named: PullRef,
}

impl Found {
    /// `owner/repo#12` or `group/project!12`, as the forge writes the repository.
    pub(super) fn name(&self) -> String {
        PullRef {
            repo: self.repo.clone(),
            ..self.named.clone()
        }
        .name()
    }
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
    let kind = named.provider();
    let forge_name = if named.gitlab { "GitLab" } else { "GitHub" };
    let none = || {
        ToolError::Invalid(format!(
            "no {forge_name} connection of this workspace reaches {}",
            named.repo
        ))
    };
    let source = st
        .integrations
        .get(kind.name())
        .and_then(|e| e.connector.sync.clone())
        .ok_or_else(none)?;
    let connections = sqlx::query!(
        r#"SELECT c.id, c.external_id,
                  (SELECT s.stream FROM connection_streams s
                   WHERE s.connection_id = c.id AND lower(s.stream) = lower($2)) AS "stream?"
           FROM connections c
           WHERE c.workspace_id = $1 AND c.provider = $3 AND c.revoked_at IS NULL
           ORDER BY c.created_at"#,
        ws,
        named.repo,
        kind.name()
    )
    .fetch_all(&st.pg)
    .await
    .map_err(unavailable)?;
    for c in connections {
        // Named by its address: only that instance's connections (ids start with its host).
        let on = c.external_id.rsplit_once(':').map_or("", |(h, _)| h);
        if named.host.as_deref().is_some_and(|h| h != on) {
            continue;
        }
        let forge = crate::integrations::sync::forge(st, kind.name(), &c.external_id);
        let provider = ConnectionRef::new(kind.clone(), c.external_id).local(c.id);
        // Not read yet: ask the forge what the connection reaches.
        let repo = match c.stream {
            Some(repo) => repo,
            None => {
                let reached = match source.streams(&provider).await {
                    Ok(reached) => reached,
                    // A connection the forge no longer accepts reaches nothing.
                    Err(ConnectorError::Revoked) => continue,
                    Err(e) => return Err(unavailable(e)),
                };
                match reached
                    .into_iter()
                    .find(|s| s.0.eq_ignore_ascii_case(&named.repo))
                {
                    Some(s) => s.0,
                    None => continue,
                }
            }
        };
        let item = match source
            .item(&provider, &Stream(repo.clone()), named.number)
            .await
        {
            Ok(item) => item,
            Err(ConnectorError::NotFound) => {
                return Err(ToolError::Invalid(format!(
                    "there is no {} {}",
                    named.noun(),
                    named.name()
                )));
            }
            Err(e) => return Err(unavailable(e)),
        };
        return match forge.listed(&repo, &item) {
            Ok(crate::github::payload::Event::Pull(pull)) => Ok(Found {
                connection: c.id,
                provider,
                repo,
                pull,
                named: named.clone(),
            }),
            _ => Err(ToolError::Invalid(format!(
                "{forge_name}'s answer could not be read"
            ))),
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

    fn reads(&self) -> bool {
        true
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
        let links = crate::api::code_links_json(&seen, row.id);
        let branches = crate::api_branch::branches_json(&seen, row.id);
        Ok(Outcome {
            result: json!({
                "identifier": identifier,
                "title": all["title"],
                "status": all["state"]["name"],
                "description": all["description"],
                "assignee": all["assignee"],
                "links": links,
                "branches": branches,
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
                description: "Read a pull request of a connected GitHub repository, or a merge \
                              request of a connected GitLab project: title, description, branch \
                              and state.",
                input: json!({
                    "type": "object",
                    "properties": {
                        "pull_request": {
                            "type": "string",
                            "description": PULL_REQUEST_DOC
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

/// How the tools ask for a pull or merge request.
pub(super) const PULL_REQUEST_DOC: &str = "owner/repository#number or its address on GitHub; \
                                           for GitLab, group/project!number or its address on \
                                           this server's GitLab";

/// Longest description handed to a model.
const MAX_BODY: usize = 8_000;

#[async_trait]
impl Tool for GetPullRequest {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn reads(&self) -> bool {
        true
    }

    async fn preview(&self, ctx: &ActingContext, value: &J) -> Result<Preview, ToolError> {
        let wanted: PullInput = input(value)?;
        let named = PullRef::named(&self.st, &wanted.pull_request)?;
        super::access::pull_requests(&self.st, &auth(ctx)).await?;
        Ok(read_preview(format!(
            "Read {} {}",
            named.noun(),
            named.name()
        )))
    }

    async fn run(
        &self,
        ctx: &ActingContext,
        value: &J,
        _: &[tools::Target],
    ) -> Result<Outcome, ToolError> {
        let wanted: PullInput = input(value)?;
        let found = pull(
            &self.st,
            ctx,
            &PullRef::named(&self.st, &wanted.pull_request)?,
        )
        .await?;
        let name = found.name();
        let p = found.pull;
        Ok(Outcome {
            result: json!({
                "pull_request": name,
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

    const CORP: &[&str] = &["https://gitlab.com", "https://gitlab.corp.example"];

    #[test]
    fn pull_requests_are_named_one_way_or_by_address() {
        let want = PullRef {
            repo: "Acme/app".into(),
            number: 12,
            gitlab: false,
            host: None,
        };
        for text in ["Acme/app#12", " https://github.com/Acme/app/pull/12/ "] {
            assert_eq!(PullRef::parse(text, &[]).unwrap(), want, "{text}");
            assert_eq!(PullRef::parse(text, CORP).unwrap(), want, "{text}");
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
            assert!(PullRef::parse(bad, CORP).is_err(), "{bad}");
        }
    }

    #[test]
    fn merge_requests_are_named_one_way_or_by_their_address_on_this_gitlab() {
        let corp = |host: Option<&str>| PullRef {
            repo: "hw/fw/Lamp.app".into(),
            number: 57,
            gitlab: true,
            host: host.map(str::to_string),
        };
        assert_eq!(
            PullRef::parse("hw/fw/Lamp.app!57", CORP).unwrap(),
            corp(None)
        );
        let want = corp(Some("gitlab.corp.example"));
        for text in [
            " https://gitlab.corp.example/hw/fw/Lamp.app/-/merge_requests/57 ",
            "https://gitlab.corp.example/hw/fw/Lamp.app/-/merge_requests/57/",
            "https://gitlab.corp.example/hw/fw/Lamp.app/-/merge_requests/57/diffs",
            "https://gitlab.corp.example/hw/fw/Lamp.app/-/merge_requests/57#note_9",
            "https://gitlab.corp.example/hw/fw/Lamp.app/-/merge_requests/57?tab=pipelines",
            "http://gitlab.corp.example/hw/fw/Lamp.app/-/merge_requests/57",
        ] {
            assert_eq!(PullRef::parse(text, CORP).unwrap(), want, "{text}");
        }
        assert_eq!(want.name(), "hw/fw/Lamp.app!57");
        assert_eq!(want.noun(), "merge request");
        // On gitlab.com, the other instance this server reads.
        let on_gitlab = "https://gitlab.com/hw/fw/Lamp.app/-/merge_requests/57";
        assert_eq!(
            PullRef::parse(on_gitlab, CORP).unwrap(),
            corp(Some("gitlab.com"))
        );
        let said = |text: &str, gitlab| match PullRef::parse(text, gitlab) {
            Err(ToolError::Invalid(why)) => why,
            other => panic!("{text}: {other:?}"),
        };
        assert!(said("a/b!1", &[]).contains("not connected"));
        assert!(
            said("https://gitlab.example.org/a/b/-/merge_requests/1", CORP)
                .contains("https://gitlab.com or https://gitlab.corp.example")
        );
        assert!(
            said(
                "https://gitlab.corp.example.evil.test/a/b/-/merge_requests/1",
                CORP
            )
            .contains("this server's GitLab")
        );
        assert!(said("https://gitlab.corp.example/a/b/-/issues/7", CORP).contains("not linked"));
        for bad in [
            "a!1",
            "a/b!0",
            "a/b!-3",
            "a/b!x",
            "a/../b!1",
            "a//b!1",
            "https://gitlab.corp.example/a/b/-/merge_requests/0",
            "https://gitlab.corp.example/a/-/merge_requests/1",
            "https://gitlab.corp.example/a/b/-/pipelines/1",
        ] {
            assert!(PullRef::parse(bad, CORP).is_err(), "{bad}");
        }
    }
}
