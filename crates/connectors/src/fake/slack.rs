//! A stand-in for Slack, in memory: the install (`oauth.v2.access`, with rotating tokens), Sign in
//! with Slack, channels, and the Web API methods Tracklet calls, each recorded. It also signs
//! requests as Slack does, for tests to send to the server.
//!
//! Owns: `FakeSlack`, `Call`, `SIGNING_SECRET`.
//! Not allowed: use outside tests and local trials.
use crate::slack::Settings;
use crate::{Secret, slack::sign};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub const CLIENT_ID: &str = "fake-slack-client";
pub const CLIENT_SECRET: &str = "fake-slack-secret";
pub const SIGNING_SECRET: &str = "fake-slack-signing-secret";
pub const APP_ID: &str = "A0FAKE";

/// A Web API call the stand-in took.
#[derive(Clone, Debug)]
pub struct Call {
    pub method: String,
    pub body: Value,
}

#[derive(Default)]
struct FakeState {
    next: u64,
    /// Install codes: the Slack workspace they install in.
    codes: HashMap<String, (String, String)>,
    /// Sign-in codes: (user, team, nonce).
    identity_codes: HashMap<String, (String, String, String)>,
    /// Live bot tokens and refresh tokens, by Slack workspace.
    tokens: HashMap<String, String>,
    refresh: HashMap<String, String>,
    /// Channels by Slack workspace: id, name, shared.
    channels: BTreeMap<String, Vec<(String, String, bool)>>,
    calls: Vec<Call>,
    /// Tokens live this long (seconds); 0: no rotation.
    life: i64,
    enterprise: bool,
}

type Shared = Arc<Mutex<FakeState>>;

pub struct FakeSlack {
    state: Shared,
    pub url: String,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for FakeSlack {
    fn drop(&mut self) {
        self.server.abort();
    }
}

impl FakeSlack {
    pub async fn start() -> anyhow::Result<Self> {
        let state: Shared = Arc::new(Mutex::new(FakeState {
            life: 43_200,
            ..Default::default()
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}", listener.local_addr()?);
        let app = Router::new()
            .route("/api/{method}", post(api))
            .with_state(state.clone());
        let server = tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, app).await {
                tracing::error!(error = %e, "the fake Slack stopped");
            }
        });
        Ok(Self { state, url, server })
    }

    /// Settings of an app registered with this stand-in.
    pub fn settings(&self, callback: &str, identity_callback: &str) -> Settings {
        Settings {
            api_url: format!("{}/api", self.url),
            web_url: self.url.clone(),
            client_id: CLIENT_ID.into(),
            client_secret: Secret::new(CLIENT_SECRET),
            app_id: APP_ID.into(),
            callback: callback.into(),
            identity_callback: identity_callback.into(),
        }
    }

    /// The code Slack gives back after an install in Slack workspace `team`.
    pub fn install_code(&self, team: &str, name: &str) -> String {
        let mut s = self.state.lock();
        s.next += 1;
        let code = format!("install-{}", s.next);
        s.codes.insert(code.clone(), (team.into(), name.into()));
        code
    }

    /// The code Slack gives back after `user` of `team` signed in, for the flow that began at
    /// `authorize_url` (its nonce is kept for the ID token).
    pub fn identity_code(&self, user: &str, team: &str, authorize_url: &str) -> String {
        let nonce = url::Url::parse(authorize_url)
            .ok()
            .and_then(|u| {
                u.query_pairs()
                    .find(|(k, _)| k == "nonce")
                    .map(|(_, v)| v.into_owned())
            })
            .unwrap_or_default();
        let mut s = self.state.lock();
        s.next += 1;
        let code = format!("who-{}", s.next);
        s.identity_codes
            .insert(code.clone(), (user.into(), team.into(), nonce));
        code
    }

    /// A public channel of `team`; `shared` with another organisation or not.
    pub fn channel(&self, team: &str, id: &str, name: &str, shared: bool) {
        self.state
            .lock()
            .channels
            .entry(team.into())
            .or_default()
            .push((id.into(), name.into(), shared));
    }

    /// Install organisation-wide from now on.
    pub fn enterprise(&self) {
        self.state.lock().enterprise = true;
    }

    /// The Web API calls taken, oldest first.
    pub fn calls(&self) -> Vec<Call> {
        self.state.lock().calls.clone()
    }

    /// The calls of one method.
    pub fn calls_of(&self, method: &str) -> Vec<Value> {
        self.calls()
            .into_iter()
            .filter(|c| c.method == method)
            .map(|c| c.body)
            .collect()
    }

    /// Every token of `team` stops working, as after an uninstall.
    pub fn revoke(&self, team: &str) {
        let mut s = self.state.lock();
        s.tokens.retain(|_, t| t != team);
        s.refresh.retain(|_, t| t != team);
    }

    /// Whether `team` has a live token.
    pub fn installed(&self, team: &str) -> bool {
        self.state.lock().tokens.values().any(|t| t == team)
    }

    /// Headers Slack sends with `body` signed now (or at `at`, Unix seconds).
    pub fn signed(&self, body: &[u8], at: Option<i64>) -> Vec<(String, String)> {
        let at = at.unwrap_or_else(|| super::time::now() as i64).to_string();
        vec![
            ("x-slack-request-timestamp".into(), at.clone()),
            (
                "x-slack-signature".into(),
                sign::signature(SIGNING_SECRET, &at, body),
            ),
        ]
    }
}

fn ok(mut v: Value) -> Response {
    v["ok"] = json!(true);
    Json(v).into_response()
}

fn err(code: &str) -> Response {
    Json(json!({ "ok": false, "error": code })).into_response()
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get("authorization")?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::to_string)
}

fn issue(s: &mut FakeState, team: &str) -> Value {
    s.next += 1;
    let access = format!("xoxe.xoxb-{}-{}", team, s.next);
    s.tokens.insert(access.clone(), team.into());
    let mut v = json!({ "access_token": access, "token_type": "bot" });
    if s.life > 0 {
        let refresh = format!("xoxe-1-{}-{}", team, s.next);
        s.refresh.insert(refresh.clone(), team.into());
        v["refresh_token"] = json!(refresh);
        v["expires_in"] = json!(s.life);
    }
    v
}

async fn api(State(state): State<Shared>, Path(method): Path<String>, req: Request) -> Response {
    let headers = req.headers().clone();
    let form = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|t| t.starts_with("application/x-www-form-urlencoded"));
    let Ok(bytes) = axum::body::to_bytes(req.into_body(), 1 << 20).await else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    // Read methods take a form only, as Slack's do: a JSON body's arguments are not seen.
    let reads = matches!(
        method.as_str(),
        "conversations.list" | "conversations.info" | "chat.getPermalink"
    );
    let body: Value = if form {
        let map: serde_json::Map<String, Value> = url::form_urlencoded::parse(&bytes)
            .map(|(k, v)| {
                let v = v.into_owned();
                // What a form carries as JSON (blocks, flags, numbers) is read back as such.
                let value = serde_json::from_str::<Value>(&v)
                    .ok()
                    .filter(|j| j.is_array() || j.is_object() || j.is_boolean())
                    .unwrap_or(Value::String(v));
                (k.into_owned(), value)
            })
            .collect();
        Value::Object(map)
    } else if reads {
        json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    let mut s = state.lock();
    s.calls.push(Call {
        method: method.clone(),
        body: body.clone(),
    });
    let text = |k: &str| body[k].as_str().unwrap_or_default().to_string();
    match method.as_str() {
        "oauth.v2.access" => {
            if text("client_id") != CLIENT_ID || text("client_secret") != CLIENT_SECRET {
                return err("invalid_client");
            }
            if text("grant_type") == "refresh_token" {
                let Some(team) = s.refresh.remove(&text("refresh_token")) else {
                    return err("invalid_refresh_token");
                };
                let mut v = issue(&mut s, &team);
                v["team"] = json!({ "id": team });
                v["app_id"] = json!(APP_ID);
                return ok(v);
            }
            let Some((team, name)) = s.codes.remove(&text("code")) else {
                return err("invalid_code");
            };
            let mut v = issue(&mut s, &team);
            v["team"] = json!({ "id": team, "name": name });
            v["app_id"] = json!(APP_ID);
            v["bot_user_id"] = json!("UBOT");
            v["is_enterprise_install"] = json!(s.enterprise);
            ok(v)
        }
        "openid.connect.token" => {
            if text("client_id") != CLIENT_ID || text("client_secret") != CLIENT_SECRET {
                return err("invalid_client");
            }
            let Some((user, team, nonce)) = s.identity_codes.remove(&text("code")) else {
                return err("invalid_code");
            };
            let claims = json!({
                "iss": "https://slack.com", "aud": CLIENT_ID, "nonce": nonce,
                "exp": super::time::now() + 300,
                "https://slack.com/user_id": user, "https://slack.com/team_id": team,
                "name": format!("{user} in Slack"),
            });
            let token = format!("e30.{}.sig", URL_SAFE_NO_PAD.encode(claims.to_string()));
            ok(json!({ "access_token": "xoxp-person", "id_token": token }))
        }
        _ => {
            let Some(team) = bearer(&headers).and_then(|t| s.tokens.get(&t).cloned()) else {
                return err("invalid_auth");
            };
            let channels = s.channels.get(&team).cloned().unwrap_or_default();
            let channel_json = |(id, name, shared): &(String, String, bool)| {
                json!({ "id": id, "name": name, "is_channel": true, "is_private": false,
                        "is_archived": false, "is_ext_shared": shared, "is_shared": shared })
            };
            match method.as_str() {
                "conversations.list" => ok(json!({
                    "channels": channels.iter().map(channel_json).collect::<Vec<_>>(),
                    "response_metadata": { "next_cursor": "" },
                })),
                "conversations.info" => match channels.iter().find(|c| c.0 == text("channel")) {
                    Some(c) => ok(json!({ "channel": channel_json(c) })),
                    None => err("channel_not_found"),
                },
                "chat.getPermalink" => ok(json!({
                    "permalink": format!("https://fake.slack.test/archives/{}/p{}",
                        text("channel"), text("message_ts").replace('.', "")),
                })),
                "apps.uninstall" => {
                    s.tokens.retain(|_, t| *t != team);
                    s.refresh.retain(|_, t| *t != team);
                    ok(json!({}))
                }
                "chat.postMessage" | "chat.postEphemeral" | "chat.unfurl" | "views.open" => {
                    ok(json!({ "ts": "1.000" }))
                }
                _ => err("unknown_method"),
            }
        }
    }
}
