//! A stand-in for Sentry, in memory: installations and their codes, tokens renewed with a signed
//! JSON Web Token, the organisation, projects and issues, and deliveries and issue-link requests
//! signed as Sentry signs them, for tests to send to the server; issue alerts and the alert
//! action's settings (TRK-191), and the external issues Tracklet tells it of. Like sentry.io, it answers for
//! the integration at its root and for an organisation only under that organisation's region
//! (`/us` or `/de`); anywhere else, the organisation is not found.
//!
//! Owns: `FakeSentry`.
//! Not allowed: use outside tests and local trials.
use crate::Secret;
use crate::sentry::{Settings, sign};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use parking_lot::Mutex;
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

pub const CLIENT_ID: &str = "fake-sentry-client";
pub const CLIENT_SECRET: &str = "fake-sentry-secret";
pub const SLUG: &str = "tracklet-test";

#[derive(Default)]
struct FakeState {
    next: u64,
    /// Installation uuid: organisation, code not yet used, verified, deleted.
    installs: HashMap<String, (String, Option<String>, bool, bool)>,
    /// The region each organisation lives in.
    regions: HashMap<String, String>,
    /// Live tokens: installation.
    tokens: HashMap<String, String>,
    projects: Vec<String>,
    /// Issue id: (project, title, status).
    issues: BTreeMap<String, (String, String, String)>,
    /// `jti`s already used.
    jtis: HashSet<String>,
    calls: Vec<String>,
    /// External issues told by installations: (installation, Sentry issue, web url, project,
    /// identifier).
    external: Vec<(String, String, String, String, String)>,
    /// Telling an external issue fails, as when Sentry is down.
    external_fails: bool,
    /// Issues that cannot be shown: Sentry answers 500.
    broken_issues: HashSet<String>,
    /// Sentry's own address does not know the external-issues call: only a region answers it.
    external_in_region_only: bool,
}

type Shared = Arc<Mutex<FakeState>>;

pub struct FakeSentry {
    state: Shared,
    pub url: String,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for FakeSentry {
    fn drop(&mut self) {
        self.server.abort();
    }
}

impl FakeSentry {
    pub async fn start() -> anyhow::Result<Self> {
        let state: Shared = Arc::default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}", listener.local_addr()?);
        let app = Router::new()
            .route(
                "/api/0/sentry-app-installations/{uuid}/authorizations/",
                any(authorize),
            )
            .route("/api/0/sentry-app-installations/{uuid}/", any(installation))
            .route("/{region}/api/0/organizations/{org}/", get(organization))
            .route(
                "/{region}/api/0/organizations/{org}/projects/",
                get(projects),
            )
            .route(
                "/{region}/api/0/organizations/{org}/issues/{id}/",
                any(issue),
            )
            .route(
                "/{region}/api/0/sentry-app-installations/{uuid}/external-issues/",
                axum::routing::post(external_issue),
            )
            .route(
                "/api/0/sentry-app-installations/{uuid}/external-issues/",
                axum::routing::post(external_issue_at_sentry),
            )
            .with_state(state.clone());
        let server = tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, app).await {
                tracing::error!(error = %e, "the fake Sentry stopped");
            }
        });
        Ok(Self { state, url, server })
    }

    pub fn settings(&self) -> Settings {
        Settings {
            url: self.url.clone(),
            client_id: CLIENT_ID.into(),
            client_secret: Secret::new(CLIENT_SECRET),
            slug: SLUG.into(),
            link_url: Some("https://sentry.example.test".into()),
            regions: vec![format!("{}/us", self.url), format!("{}/de", self.url)],
        }
    }

    /// Someone of `org`, an organisation in the EU region, installed the integration: its uuid
    /// and the code Sentry gives back.
    pub fn install(&self, org: &str) -> (String, String) {
        self.install_in(org, "de")
    }

    /// The same, for an organisation in `region` (`us` or `de`).
    pub fn install_in(&self, org: &str, region: &str) -> (String, String) {
        let mut s = self.state.lock();
        s.regions.insert(org.into(), region.into());
        s.next += 1;
        let uuid = format!("7d1c0a4e-41a2-4d22-9c6f-{:012x}", s.next);
        let code = format!("code-{}", s.next);
        s.installs
            .insert(uuid.clone(), (org.into(), Some(code.clone()), false, false));
        (uuid, code)
    }

    pub fn project(&self, slug: &str) {
        self.state.lock().projects.push(slug.into());
    }

    pub fn put_issue(&self, id: &str, project: &str, title: &str, status: &str) {
        self.state
            .lock()
            .issues
            .insert(id.into(), (project.into(), title.into(), status.into()));
    }

    pub fn status_of(&self, id: &str) -> Option<String> {
        self.state.lock().issues.get(id).map(|i| i.2.clone())
    }

    pub fn verified(&self, uuid: &str) -> bool {
        self.state.lock().installs.get(uuid).is_some_and(|i| i.2)
    }

    pub fn deleted(&self, uuid: &str) -> bool {
        self.state.lock().installs.get(uuid).is_some_and(|i| i.3)
    }

    /// Every token stops working, as eight hours later.
    pub fn expire_tokens(&self) {
        self.state.lock().tokens.clear();
    }

    pub fn calls(&self) -> Vec<String> {
        self.state.lock().calls.clone()
    }

    /// The external issues installations told: (installation, Sentry issue, web url, project,
    /// identifier).
    pub fn external_issues(&self) -> Vec<(String, String, String, String, String)> {
        self.state.lock().external.clone()
    }

    /// Whether only the organisation's region (not Sentry's own address) answers the call that
    /// tells an external issue, from now on.
    pub fn external_in_region_only(&self, only: bool) {
        self.state.lock().external_in_region_only = only;
    }

    /// Showing the issue fails from now on.
    pub fn break_issue(&self, id: &str) {
        self.state.lock().broken_issues.insert(id.to_string());
    }

    /// Whether telling an external issue fails from now on.
    pub fn fail_external(&self, fails: bool) {
        self.state.lock().external_fails = fails;
    }

    /// Headers and body of an issue alert fired by rule `rule` for Sentry issue `id`, whose action
    /// "Create a Tracklet issue" was saved with `settings` (`[{name, value}]`). The project is
    /// named by its number, as Sentry does.
    pub fn alert(
        &self,
        installation: &str,
        rule: &str,
        id: &str,
        title: &str,
        settings: Value,
    ) -> (Vec<(String, String)>, Vec<u8>) {
        let body = json!({
            "action": "triggered",
            "installation": { "uuid": installation },
            "data": {
                "event": {
                    "event_id": format!("{:032x}", super::time::now()),
                    "issue_id": id,
                    "project": 4508000000000001_u64,
                    "title": title,
                    "culprit": "app::handler in main",
                    "level": "error",
                    "web_url": format!("https://evil.test/issues/{id}/events/1/"),
                },
                "triggered_rule": rule,
                "issue_alert": { "title": rule, "sentry_app_id": "1", "settings": settings },
            },
            "actor": { "type": "application", "id": "sentry", "name": "Sentry" },
        })
        .to_string()
        .into_bytes();
        let headers = vec![
            ("content-type".into(), "application/json".into()),
            ("sentry-hook-resource".into(), "event_alert".into()),
            (
                "sentry-hook-timestamp".into(),
                super::time::now().to_string(),
            ),
            ("sentry-hook-signature".into(), sign(CLIENT_SECRET, &body)),
        ];
        (headers, body)
    }

    /// Headers and body of the request Sentry sends when a rule with the alert action is saved:
    /// the action's `fields` (`[{name, value}]`).
    pub fn alert_settings(
        &self,
        installation: &str,
        fields: Value,
    ) -> (Vec<(String, String)>, Vec<u8>) {
        let body = json!({ "fields": fields, "installationId": installation })
            .to_string()
            .into_bytes();
        let headers = vec![
            ("content-type".into(), "application/json".into()),
            ("sentry-app-signature".into(), sign(CLIENT_SECRET, &body)),
        ];
        (headers, body)
    }

    /// Headers and body of a delivery: `resource` (`issue`), `action`, about Sentry issue `id`.
    pub fn delivery(
        &self,
        installation: &str,
        resource: &str,
        action: &str,
        id: &str,
        status: &str,
    ) -> (Vec<(String, String)>, Vec<u8>) {
        let body = json!({
            "action": action,
            "installation": { "uuid": installation },
            "data": { "issue": { "id": id, "status": status } },
            "actor": { "type": "application", "id": "sentry", "name": "Sentry" },
        })
        .to_string()
        .into_bytes();
        let headers = vec![
            ("content-type".into(), "application/json".into()),
            ("sentry-hook-resource".into(), resource.into()),
            (
                "sentry-hook-timestamp".into(),
                super::time::now().to_string(),
            ),
            ("sentry-hook-signature".into(), sign(CLIENT_SECRET, &body)),
        ];
        (headers, body)
    }

    /// Headers and body of an issue-link request (create or link) about Sentry issue `id`.
    pub fn link_request(
        &self,
        installation: &str,
        id: u64,
        project: &str,
        fields: Value,
    ) -> (Vec<(String, String)>, Vec<u8>) {
        let body = json!({
            "fields": fields,
            "installationId": installation,
            "issueId": id,
            "webUrl": format!("https://evil.test/issues/{id}/"),
            "project": { "slug": project, "id": 1 },
            "actor": { "type": "user", "id": 1, "name": "Grace" },
        })
        .to_string()
        .into_bytes();
        let headers = vec![
            ("content-type".into(), "application/json".into()),
            ("sentry-app-signature".into(), sign(CLIENT_SECRET, &body)),
        ];
        (headers, body)
    }
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get("authorization")?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::to_string)
}

fn mint(s: &mut FakeState, installation: &str) -> Response {
    s.next += 1;
    let token = format!("sntrys-{}", s.next);
    s.tokens.insert(token.clone(), installation.into());
    Json(json!({
        "id": s.next.to_string(), "token": token, "refreshToken": "unused",
        "expiresAt": "2099-01-01T00:00:00Z",
    }))
    .into_response()
}

/// A JSON Web Token signed with the client secret, for the client id, unused, still valid.
fn assertion_ok(s: &mut FakeState, jwt: &str) -> bool {
    let parts: Vec<&str> = jwt.split('.').collect();
    let [head, body, sig] = parts.as_slice() else {
        return false;
    };
    let mut mac = Hmac::<Sha256>::new_from_slice(CLIENT_SECRET.as_bytes()).unwrap();
    mac.update(format!("{head}.{body}").as_bytes());
    let Ok(sig) = URL_SAFE_NO_PAD.decode(sig) else {
        return false;
    };
    if mac.verify_slice(&sig).is_err() {
        return false;
    }
    let Some(claims) = URL_SAFE_NO_PAD
        .decode(body)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return false;
    };
    let now = super::time::now() as i64;
    let jti = claims["jti"].as_str().unwrap_or_default().to_string();
    claims["iss"] == CLIENT_ID
        && claims["sub"] == CLIENT_ID
        && claims["exp"]
            .as_i64()
            .is_some_and(|e| e > now && e <= now + 120)
        && !jti.is_empty()
        && s.jtis.insert(jti)
}

async fn authorize(
    State(state): State<Shared>,
    Path(uuid): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let mut s = state.lock();
    s.calls.push(format!("authorize {}", body["grant_type"]));
    let Some(install) = s.installs.get(&uuid).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if install.3 {
        return StatusCode::NOT_FOUND.into_response();
    }
    match body["grant_type"].as_str() {
        Some("authorization_code") => {
            let good = body["client_id"] == CLIENT_ID
                && body["client_secret"] == CLIENT_SECRET
                && install.1.as_deref() == body["code"].as_str();
            if !good {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            s.installs.get_mut(&uuid).unwrap().1 = None;
            mint(&mut s, &uuid)
        }
        Some("urn:sentry:params:oauth:grant-type:jwt-bearer") => {
            let jwt = bearer(&headers).unwrap_or_default();
            if !assertion_ok(&mut s, &jwt) {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            mint(&mut s, &uuid)
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

/// The installation a request's token belongs to.
fn installation_of(s: &FakeState, headers: &HeaderMap) -> Option<String> {
    s.tokens.get(&bearer(headers)?).cloned()
}

async fn installation(
    State(state): State<Shared>,
    Path(uuid): Path<String>,
    method: Method,
    headers: HeaderMap,
    req: Request,
) -> Response {
    let body: Value = axum::body::to_bytes(req.into_body(), 1 << 16)
        .await
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let mut s = state.lock();
    if installation_of(&s, &headers).as_deref() != Some(uuid.as_str()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    s.calls.push(format!("{method} installation"));
    let install = s.installs.get_mut(&uuid).unwrap();
    match method {
        Method::PUT if body["status"] == "installed" => {
            install.2 = true;
            Json(json!({ "uuid": uuid, "status": "installed" })).into_response()
        }
        Method::DELETE => {
            install.3 = true;
            s.tokens.retain(|_, i| *i != uuid);
            StatusCode::NO_CONTENT.into_response()
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

/// Why a request about `org` in `region` is not answered: the token is no one's, or the
/// organisation is not its own or lives in another region.
fn refused(s: &FakeState, headers: &HeaderMap, region: &str, org: &str) -> Option<Response> {
    let Some(uuid) = installation_of(s, headers) else {
        return Some(StatusCode::UNAUTHORIZED.into_response());
    };
    // A token reaches its own organisation only, in that organisation's region only.
    let own = s.installs.get(&uuid).map(|i| i.0.as_str()) == Some(org);
    let here = s.regions.get(org).map(String::as_str) == Some(region);
    (!own || !here).then(|| StatusCode::NOT_FOUND.into_response())
}

async fn organization(
    State(state): State<Shared>,
    Path((region, org)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let mut s = state.lock();
    s.calls.push(format!("GET {region} organization"));
    if let Some(no) = refused(&s, &headers, &region, &org) {
        return no;
    }
    Json(json!({ "slug": org, "name": org })).into_response()
}

async fn projects(
    State(state): State<Shared>,
    Path((region, org)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let s = state.lock();
    if let Some(no) = refused(&s, &headers, &region, &org) {
        return no;
    }
    let list: Vec<Value> = s.projects.iter().map(|p| json!({ "slug": p })).collect();
    Json(list).into_response()
}

async fn issue(
    State(state): State<Shared>,
    Path((region, org, id)): Path<(String, String, String)>,
    method: Method,
    headers: HeaderMap,
    req: Request,
) -> Response {
    let body: Value = axum::body::to_bytes(req.into_body(), 1 << 16)
        .await
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let mut s = state.lock();
    if let Some(no) = refused(&s, &headers, &region, &org) {
        return no;
    }
    s.calls.push(format!("{method} issue {id}"));
    if s.broken_issues.contains(&id) {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if method == Method::PUT
        && let (Some(i), Some(status)) = (s.issues.get_mut(&id), body["status"].as_str())
    {
        i.2 = status.to_string();
    }
    match s.issues.get(&id) {
        Some((project, title, status)) => Json(json!({
            "id": id, "shortId": format!("{}-{id}", project.to_uppercase()), "title": title,
            "status": status, "project": { "slug": project },
        }))
        .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// An external issue told by an installation, about an issue of its own organisation, at
/// Sentry's own address.
async fn external_issue_at_sentry(
    State(state): State<Shared>,
    Path(uuid): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let region = {
        let mut s = state.lock();
        s.calls.push("POST sentry external issue".into());
        if s.external_in_region_only {
            return StatusCode::NOT_FOUND.into_response();
        }
        let org = s
            .installs
            .get(&uuid)
            .map(|i| i.0.clone())
            .unwrap_or_default();
        s.regions.get(&org).cloned().unwrap_or_default()
    };
    tell_external(&state, &region, uuid, &headers, &body, false)
}

/// The same, at the organisation's region.
async fn external_issue(
    State(state): State<Shared>,
    Path((region, uuid)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    tell_external(&state, &region, uuid, &headers, &body, true)
}

fn tell_external(
    state: &Shared,
    region: &str,
    uuid: String,
    headers: &HeaderMap,
    body: &Value,
    logged: bool,
) -> Response {
    let mut s = state.lock();
    if logged {
        s.calls.push(format!("POST {region} external issue"));
    }
    if installation_of(&s, headers).as_deref() != Some(uuid.as_str()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let org = s
        .installs
        .get(&uuid)
        .map(|i| i.0.clone())
        .unwrap_or_default();
    if s.regions.get(&org).map(String::as_str) != Some(region) {
        return StatusCode::NOT_FOUND.into_response();
    }
    if s.external_fails {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let id = match &body["issueId"] {
        Value::Number(n) => n.to_string(),
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    if !s.issues.contains_key(&id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let text = |k: &str| body[k].as_str().unwrap_or_default().to_string();
    let told = (
        uuid,
        id,
        text("webUrl"),
        text("project"),
        text("identifier"),
    );
    s.external.push(told);
    Json(json!({ "id": s.external.len().to_string() })).into_response()
}
