//! A stand-in for GitLab, in memory: OAuth with PKCE and rotating refresh tokens, personal access
//! tokens with scopes and an end date, the user, projects (maintainers and reporters), merge
//! requests and project hooks, and deliveries signed with the secrets the
//! connector gave each hook. Tests change its state and make it misbehave.
//!
//! Owns: `FakeGitLab`, `MergeRequest`, `GitLabDelivery`.
//! Not allowed: use outside tests and local trials.
use crate::Secret;
use crate::gitlab::Settings;
use aws_lc_rs::digest::{SHA256, digest};
use axum::extract::{Form, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use parking_lot::Mutex;
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub const CLIENT_ID: &str = "fake-gitlab-client";
pub const CLIENT_SECRET: &str = "fake-gitlab-secret";

#[derive(Clone, Debug)]
pub struct MergeRequest {
    pub iid: i64,
    pub title: String,
    pub description: String,
    pub branch: String,
    pub draft: bool,
    /// `opened`, `closed` or `merged`.
    pub state: &'static str,
    pub from_fork: bool,
    /// Unix seconds.
    pub updated: i64,
}

impl MergeRequest {
    pub fn open(iid: i64, title: &str, branch: &str) -> Self {
        MergeRequest {
            iid,
            title: title.into(),
            description: String::new(),
            branch: branch.into(),
            draft: false,
            state: "opened",
            from_fork: false,
            updated: super::time::now() as i64,
        }
    }

    fn json(&self, project: &Project, base: &str) -> Value {
        let at = super::rfc3339(self.updated as u64);
        json!({
            "id": 100_000 + self.iid,
            "iid": self.iid,
            "project_id": project.id,
            "title": self.title,
            "description": self.description,
            "state": self.state,
            "draft": self.draft,
            "source_branch": self.branch,
            "target_branch": "main",
            "source_project_id": if self.from_fork { project.id + 1 } else { project.id },
            "target_project_id": project.id,
            "updated_at": at,
            "web_url": format!("{base}/{}/-/merge_requests/{}", project.path, self.iid),
            "references": { "full": format!("{}!{}", project.path, self.iid) },
        })
    }
}

/// A delivery as GitLab would send it: headers and body.
pub struct GitLabDelivery {
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone)]
struct Hook {
    id: u64,
    url: String,
    token: String,
    signing: Option<String>,
    disabled: bool,
}

#[derive(Clone)]
struct Project {
    id: u64,
    path: String,
    maintainers: Vec<u64>,
    /// Members who may read but not change the project.
    reporters: Vec<u64>,
    mrs: BTreeMap<i64, MergeRequest>,
    hooks: Vec<Hook>,
}

struct Grant {
    user: u64,
    access: String,
    refresh: String,
}

struct PersonalToken {
    id: u64,
    user: u64,
    token: String,
    scopes: Vec<String>,
    /// `YYYY-MM-DD`, as GitLab gives it.
    expires_at: Option<String>,
    revoked: bool,
}

#[derive(Default)]
struct FakeState {
    users: BTreeMap<u64, String>,
    projects: BTreeMap<u64, Project>,
    /// Codes to the user and PKCE challenge they were given for.
    codes: HashMap<String, (u64, String)>,
    grants: Vec<Grant>,
    personal: Vec<PersonalToken>,
    /// Access tokens refused early (as if GitLab expired them).
    refused: Vec<String>,
    /// Requests still to be answered with a rate limit.
    limited: u32,
    calls: Vec<String>,
    /// How long access tokens live, in seconds.
    life: i64,
    next: u64,
}

type Shared = Arc<Mutex<FakeState>>;

/// A running stand-in.
pub struct FakeGitLab {
    state: Shared,
    pub url: String,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for FakeGitLab {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn mac(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes any key");
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().to_vec()
}

impl FakeGitLab {
    pub async fn start() -> anyhow::Result<Self> {
        let state: Shared = Arc::new(Mutex::new(FakeState {
            life: 7200,
            ..Default::default()
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}", listener.local_addr()?);
        let app = router(state.clone(), url.clone());
        let server = tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, app).await {
                tracing::error!(error = %e, "the fake GitLab stopped");
            }
        });
        Ok(Self { state, url, server })
    }

    /// Settings of an application registered with this stand-in.
    pub fn settings(&self, callback: &str, hook_url: &str, hook_key: &str) -> Settings {
        Settings {
            url: self.url.clone(),
            client_id: CLIENT_ID.into(),
            client_secret: Secret::new(CLIENT_SECRET),
            callback: callback.into(),
            hook_url: hook_url.into(),
            hook_key: Secret::new(hook_key),
            unsigned_hooks: false,
            token_url: None,
        }
    }

    /// A user; answers their id.
    pub fn user(&self, name: &str) -> u64 {
        let mut s = self.state.lock();
        s.next += 1;
        let id = 500 + s.next;
        s.users.insert(id, name.into());
        id
    }

    /// A project `path` maintained by `maintainers`; answers its id.
    pub fn project(&self, path: &str, maintainers: &[u64]) -> u64 {
        let mut s = self.state.lock();
        s.next += 1;
        let id = 7000 + s.next;
        s.projects.insert(
            id,
            Project {
                id,
                path: path.into(),
                maintainers: maintainers.to_vec(),
                reporters: vec![],
                mrs: BTreeMap::new(),
                hooks: vec![],
            },
        );
        id
    }

    /// The code GitLab sends back after `user` agreed, for the flow that sent `authorize_url`.
    pub fn code_for(&self, user: u64, authorize_url: &str) -> String {
        let url = url::Url::parse(authorize_url).expect("an address");
        let challenge = url
            .query_pairs()
            .find(|(k, _)| k == "code_challenge")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default();
        let mut s = self.state.lock();
        s.next += 1;
        let code = format!("code-{}", s.next);
        s.codes.insert(code.clone(), (user, challenge));
        code
    }

    /// `user` may read `project` (GitLab's Reporter), not change it.
    pub fn reporter(&self, project: u64, user: u64) {
        if let Some(p) = self.state.lock().projects.get_mut(&project) {
            p.reporters.push(user);
        }
    }

    /// A personal access token `user` made with `scopes`, ending on `expires_at`
    /// (`YYYY-MM-DD`); answers the token.
    pub fn personal_token(&self, user: u64, scopes: &[&str], expires_at: Option<&str>) -> String {
        let mut s = self.state.lock();
        s.next += 1;
        let id = s.next;
        let token = format!("glpat-fake{id}");
        s.personal.push(PersonalToken {
            id,
            user,
            token: token.clone(),
            scopes: scopes.iter().map(|x| x.to_string()).collect(),
            expires_at: expires_at.map(str::to_string),
            revoked: false,
        });
        token
    }

    /// The person revoked their personal access token at GitLab.
    pub fn revoke_personal(&self, token: &str) {
        let mut s = self.state.lock();
        s.personal
            .iter_mut()
            .filter(|t| t.token == token)
            .for_each(|t| t.revoked = true);
    }

    /// The calls that would change something at GitLab (anything but `GET`).
    pub fn writes(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|c| !c.starts_with("GET "))
            .collect()
    }

    pub fn put_mr(&self, project: u64, mr: MergeRequest) {
        if let Some(p) = self.state.lock().projects.get_mut(&project) {
            p.mrs.insert(mr.iid, mr);
        }
    }

    /// The hooks of a project, as `(url, disabled)`.
    pub fn hooks(&self, project: u64) -> Vec<(String, bool)> {
        let s = self.state.lock();
        s.projects
            .get(&project)
            .map(|p| {
                p.hooks
                    .iter()
                    .map(|h| (h.url.clone(), h.disabled))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// GitLab turns a project's hooks off (as after repeated failures).
    pub fn disable_hooks(&self, project: u64) {
        if let Some(p) = self.state.lock().projects.get_mut(&project) {
            p.hooks.iter_mut().for_each(|h| h.disabled = true);
        }
    }

    /// The person no longer maintains the project.
    pub fn leave(&self, project: u64, user: u64) {
        if let Some(p) = self.state.lock().projects.get_mut(&project) {
            p.maintainers.retain(|u| *u != user);
        }
    }

    /// Access tokens live this long from now on.
    pub fn token_life(&self, seconds: i64) {
        self.state.lock().life = seconds;
    }

    /// Refuse every access token given so far, as if they had expired early.
    pub fn expire_tokens(&self) {
        let mut s = self.state.lock();
        let all: Vec<String> = s.grants.iter().map(|g| g.access.clone()).collect();
        s.refused.extend(all);
    }

    /// The person revoked the application: every grant of `user` is gone.
    pub fn revoke_grants(&self, user: u64) {
        self.state.lock().grants.retain(|g| g.user != user);
    }

    /// Whether `user` still has a grant.
    pub fn granted(&self, user: u64) -> bool {
        self.state.lock().grants.iter().any(|g| g.user == user)
    }

    /// Answer the next `requests` with a rate limit.
    pub fn limit(&self, requests: u32) {
        self.state.lock().limited = requests;
    }

    pub fn calls(&self) -> Vec<String> {
        self.state.lock().calls.clone()
    }

    fn project_json(p: &Project, base: &str) -> Value {
        json!({
            "id": p.id,
            "path_with_namespace": p.path,
            "web_url": format!("{base}/{}", p.path),
            "default_branch": "main",
        })
    }

    /// Sign `body` for every hook of `project`, as GitLab would deliver it to each.
    fn deliveries(&self, project: u64, event: &str, body: Value, at: i64) -> Vec<GitLabDelivery> {
        let s = self.state.lock();
        let Some(p) = s.projects.get(&project) else {
            return vec![];
        };
        let body = body.to_string().into_bytes();
        p.hooks
            .iter()
            .filter(|h| !h.disabled)
            .map(|h| {
                let id = format!("msg_{}_{}", h.id, at);
                let mut headers = vec![
                    ("content-type".to_string(), "application/json".to_string()),
                    ("x-gitlab-event".to_string(), event.to_string()),
                    ("x-gitlab-token".to_string(), h.token.clone()),
                    ("webhook-id".to_string(), id.clone()),
                    ("webhook-timestamp".to_string(), at.to_string()),
                    ("x-tracklet-hook-url".to_string(), h.url.clone()),
                ];
                if let Some(signing) = &h.signing {
                    let key = STANDARD
                        .decode(signing.trim_start_matches("whsec_"))
                        .unwrap_or_default();
                    let sig = mac(
                        &key,
                        &[id.as_bytes(), b".", at.to_string().as_bytes(), b".", &body],
                    );
                    headers.push((
                        "webhook-signature".to_string(),
                        format!("v1,{}", STANDARD.encode(sig)),
                    ));
                }
                GitLabDelivery {
                    headers,
                    body: body.clone(),
                }
            })
            .collect()
    }

    /// The deliveries announcing a merge request as it is now.
    pub fn mr_deliveries(&self, project: u64, iid: i64, action: &str) -> Vec<GitLabDelivery> {
        let (body, at) = {
            let s = self.state.lock();
            let Some(p) = s.projects.get(&project) else {
                return vec![];
            };
            let Some(mr) = p.mrs.get(&iid) else {
                return vec![];
            };
            let mut attributes = mr.json(p, &self.url);
            attributes["url"] = attributes["web_url"].clone();
            attributes["action"] = json!(action);
            let body = json!({
                "object_kind": "merge_request",
                "event_type": "merge_request",
                "project": Self::project_json(p, &self.url),
                "object_attributes": attributes,
                "changes": {},
            });
            (body, super::time::now() as i64)
        };
        self.deliveries(project, "Merge Request Hook", body, at)
    }

    /// The deliveries announcing a push of `commits` (sha, message) to `branch`.
    pub fn push_deliveries(
        &self,
        project: u64,
        branch: &str,
        commits: &[(&str, &str)],
    ) -> Vec<GitLabDelivery> {
        let body = {
            let s = self.state.lock();
            let Some(p) = s.projects.get(&project) else {
                return vec![];
            };
            json!({
                "object_kind": "push",
                "ref": format!("refs/heads/{branch}"),
                "before": "0".repeat(40),
                "after": commits.last().map(|c| c.0).unwrap_or("1111111111111111111111111111111111111111"),
                "project_id": p.id,
                "project": Self::project_json(p, &self.url),
                "commits": commits.iter().map(|(sha, message)| json!({
                    "id": sha, "message": message,
                })).collect::<Vec<_>>(),
            })
        };
        self.deliveries(project, "Push Hook", body, super::time::now() as i64)
    }
}

fn bearer_token(headers: &HeaderMap) -> Result<&str, StatusCode> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)
}

/// The personal access token a request carries, if it works.
fn personal<'a>(s: &'a FakeState, headers: &HeaderMap) -> Option<&'a PersonalToken> {
    let token = bearer_token(headers).ok()?;
    s.personal.iter().find(|t| t.token == token && !t.revoked)
}

/// Who the request's bearer token signs in as: an OAuth grant, or a personal access token.
fn bearer(s: &FakeState, headers: &HeaderMap) -> Result<u64, StatusCode> {
    let token = bearer_token(headers)?;
    if s.refused.iter().any(|r| r == token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if let Some(t) = personal(s, headers) {
        return Ok(t.user);
    }
    s.grants
        .iter()
        .find(|g| g.access == token)
        .map(|g| g.user)
        .ok_or(StatusCode::UNAUTHORIZED)
}

#[derive(Clone)]
struct App {
    state: Shared,
    base: String,
}

fn router(state: Shared, base: String) -> Router {
    let app = App { state, base };
    Router::new()
        .route("/oauth/token", post(token))
        .route("/oauth/revoke", post(revoke))
        .route("/api/v4/user", get(me))
        .route("/api/v4/personal_access_tokens/self", get(token_self))
        .route("/api/v4/projects", get(projects))
        .route("/api/v4/projects/{id}", get(project))
        .route("/api/v4/projects/{id}/merge_requests", get(merge_requests))
        .route(
            "/api/v4/projects/{id}/merge_requests/{iid}",
            get(merge_request),
        )
        .route("/api/v4/projects/{id}/hooks", get(hooks).post(add_hook))
        .route("/api/v4/projects/{id}/hooks/{hook}", delete(remove_hook))
        .layer(middleware::from_fn_with_state(app.clone(), weather))
        .with_state(app)
}

async fn weather(State(a): State<App>, request: Request, next: Next) -> Response {
    let limited = {
        let mut s = a.state.lock();
        s.calls
            .push(format!("{} {}", request.method(), request.uri().path()));
        let limited = s.limited > 0;
        if limited {
            s.limited -= 1;
        }
        limited
    };
    if limited {
        return (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "30")]).into_response();
    }
    next.run(request).await
}

fn grant_error() -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": "invalid_grant" })),
    )
        .into_response()
}

async fn token(State(a): State<App>, Form(f): Form<HashMap<String, String>>) -> Response {
    let get = |k: &str| f.get(k).cloned().unwrap_or_default();
    if get("client_id") != CLIENT_ID || get("client_secret") != CLIENT_SECRET {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid_client" })),
        )
            .into_response();
    }
    let mut s = a.state.lock();
    let user = match get("grant_type").as_str() {
        "authorization_code" => {
            let Some((user, challenge)) = s.codes.remove(&get("code")) else {
                return grant_error();
            };
            let made = URL_SAFE_NO_PAD.encode(digest(&SHA256, get("code_verifier").as_bytes()));
            if made != challenge || get("redirect_uri").is_empty() {
                return grant_error();
            }
            user
        }
        "refresh_token" => {
            let refresh = get("refresh_token");
            let Some(at) = s.grants.iter().position(|g| g.refresh == refresh) else {
                return grant_error();
            };
            // Rotated: the old pair stops working.
            s.grants.remove(at).user
        }
        _ => return grant_error(),
    };
    s.next += 1;
    let n = s.next;
    let grant = Grant {
        user,
        access: format!("at-{n}"),
        refresh: format!("rt-{n}"),
    };
    let answer = json!({
        "access_token": grant.access,
        "token_type": "Bearer",
        "refresh_token": grant.refresh,
        "expires_in": s.life,
        "created_at": 0,
    });
    s.grants.push(grant);
    Json(answer).into_response()
}

async fn revoke(State(a): State<App>, Form(f): Form<HashMap<String, String>>) -> StatusCode {
    let token = f.get("token").cloned().unwrap_or_default();
    a.state
        .lock()
        .grants
        .retain(|g| g.access != token && g.refresh != token);
    StatusCode::OK
}

async fn me(State(a): State<App>, headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    let s = a.state.lock();
    let user = bearer(&s, &headers)?;
    Ok(Json(json!({ "id": user, "username": s.users.get(&user) })))
}

/// `GET /personal_access_tokens/self`: what the token carried is. OAuth tokens are not personal.
async fn token_self(State(a): State<App>, headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    let s = a.state.lock();
    bearer(&s, &headers)?;
    let t = personal(&s, &headers).ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(json!({
        "id": t.id,
        "name": "Tracklet",
        "user_id": t.user,
        "scopes": t.scopes,
        "active": !t.revoked,
        "revoked": t.revoked,
        "expires_at": t.expires_at,
    })))
}

type Params = Query<HashMap<String, String>>;

/// The project named by a numeric id or an encoded path, if `user` maintains it.
fn find<'a>(s: &'a mut FakeState, id: &str, user: u64) -> Result<&'a mut Project, StatusCode> {
    let found = s
        .projects
        .values_mut()
        .find(|p| p.id.to_string() == id || p.path == id)
        .ok_or(StatusCode::NOT_FOUND)?;
    if !found.maintainers.contains(&user) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(found)
}

/// The project named by a numeric id or an encoded path, if `user` may read it.
fn find_read<'a>(s: &'a FakeState, id: &str, user: u64) -> Result<&'a Project, StatusCode> {
    let found = s
        .projects
        .values()
        .find(|p| p.id.to_string() == id || p.path == id)
        .ok_or(StatusCode::NOT_FOUND)?;
    if !found.maintainers.contains(&user) && !found.reporters.contains(&user) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(found)
}

/// A personal access token without the `api` scope may not change anything.
fn may_write(s: &FakeState, headers: &HeaderMap) -> Result<(), StatusCode> {
    match personal(s, headers) {
        Some(t) if !t.scopes.iter().any(|x| x == "api") => Err(StatusCode::FORBIDDEN),
        _ => Ok(()),
    }
}

fn page<T: Clone>(items: &[T], q: &Params) -> (Vec<T>, bool) {
    let per: usize = q.get("per_page").and_then(|v| v.parse().ok()).unwrap_or(20);
    let page: usize = q
        .get("page")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        .max(1);
    let start = (page - 1) * per;
    let slice = items.iter().skip(start).take(per).cloned().collect();
    (slice, items.len() > start + per)
}

fn paged(items: Vec<Value>, more: bool, page: usize) -> Response {
    let next = if more {
        (page + 1).to_string()
    } else {
        String::new()
    };
    ([("x-next-page", next)], Json(Value::Array(items))).into_response()
}

async fn projects(
    State(a): State<App>,
    headers: HeaderMap,
    q: Params,
) -> Result<Response, StatusCode> {
    let s = a.state.lock();
    let user = bearer(&s, &headers)?;
    let level: u32 = q
        .get("min_access_level")
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    let mine: Vec<Value> = s
        .projects
        .values()
        .filter(|p| p.maintainers.contains(&user) || (level <= 20 && p.reporters.contains(&user)))
        .map(|p| FakeGitLab::project_json(p, &a.base))
        .collect();
    let (items, more) = page(&mine, &q);
    let n = q.get("page").and_then(|v| v.parse().ok()).unwrap_or(1);
    Ok(paged(items, more, n))
}

async fn project(
    State(a): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    let s = a.state.lock();
    let user = bearer(&s, &headers)?;
    let p = find_read(&s, &id, user)?;
    Ok(Json(FakeGitLab::project_json(p, &a.base)))
}

async fn merge_requests(
    State(a): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    q: Params,
) -> Result<Response, StatusCode> {
    let s = a.state.lock();
    let user = bearer(&s, &headers)?;
    let p = find_read(&s, &id, user)?.clone();
    let after = q.get("updated_after").cloned().unwrap_or_default();
    let mut all: Vec<Value> = p
        .mrs
        .values()
        .map(|m| m.json(&p, &a.base))
        .filter(|m| m["updated_at"].as_str().unwrap_or_default() >= after.as_str())
        .collect();
    all.sort_by(|x, y| x["updated_at"].as_str().cmp(&y["updated_at"].as_str()));
    let (items, more) = page(&all, &q);
    let n = q.get("page").and_then(|v| v.parse().ok()).unwrap_or(1);
    Ok(paged(items, more, n))
}

async fn merge_request(
    State(a): State<App>,
    headers: HeaderMap,
    Path((id, iid)): Path<(String, i64)>,
) -> Result<Json<Value>, StatusCode> {
    let s = a.state.lock();
    let user = bearer(&s, &headers)?;
    let p = find_read(&s, &id, user)?.clone();
    let mr = p.mrs.get(&iid).ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(mr.json(&p, &a.base)))
}

async fn hooks(
    State(a): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    let mut s = a.state.lock();
    let user = bearer(&s, &headers)?;
    let p = find(&mut s, &id, user)?;
    let listed: Vec<Value> = p
        .hooks
        .iter()
        .map(|h| {
            json!({
                "id": h.id,
                "url": h.url,
                "alert_status": if h.disabled { "disabled" } else { "executable" },
                "disabled_until": null,
                "signing_token_present": h.signing.is_some(),
            })
        })
        .collect();
    Ok(Json(Value::Array(listed)))
}

async fn add_hook(
    State(a): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    let mut s = a.state.lock();
    let user = bearer(&s, &headers)?;
    may_write(&s, &headers)?;
    s.next += 1;
    let hook_id = s.next;
    let p = find(&mut s, &id, user)?;
    let hook = Hook {
        id: hook_id,
        url: body["url"].as_str().unwrap_or_default().into(),
        token: body["token"].as_str().unwrap_or_default().into(),
        signing: body["signing_token"].as_str().map(str::to_string),
        disabled: false,
    };
    p.hooks.push(hook);
    Ok((StatusCode::CREATED, Json(json!({ "id": hook_id }))))
}

async fn remove_hook(
    State(a): State<App>,
    headers: HeaderMap,
    Path((id, hook)): Path<(String, u64)>,
) -> Result<StatusCode, StatusCode> {
    let mut s = a.state.lock();
    let user = bearer(&s, &headers)?;
    may_write(&s, &headers)?;
    let p = find(&mut s, &id, user)?;
    let before = p.hooks.len();
    p.hooks.retain(|h| h.id != hook);
    Ok(if p.hooks.len() < before {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::NOT_FOUND
    })
}
