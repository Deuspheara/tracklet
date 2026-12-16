//! Root view: owns the sign-in/connecting/ready stage machine and the auth network calls.
//!
//! Owns: `Root` (state + `new`), HTTP helpers for the sign-in flow, `AuthEvent` handling.
//! Entry points: `Root::new` (called from `main`). Submodules: `browser_sign_in` (passkeys through the
//! browser), `session` (local data paths,
//! connect, UI snapshot), `offline` (starting while the server does not answer), `stage`
//! (`Stage` enum and `Render`), `external` (links and notification clicks waiting for the app),
//! `onboarding` (invitations, a second workspace), `sign_out` (ending the session), `auth`
//! (re-export of the sign-in screens, `screens/auth/`).
//! Not allowed: rendering of the app itself (that is `Tracklet`) or of the auth screens.
use crate::i18n;
use gpui::{AppContext as _, Context, Entity, Subscription, Window};
use std::time::Duration;
use uuid::Uuid;
use web_time::Instant;

use crate::app::Tracklet;
pub(crate) use crate::screens::auth;
use auth::{AuthEvent, AuthView, Step};

mod browser_sign_in;
mod external;
mod offline;
mod onboarding;
mod session;
mod sign_out;
mod stage;

use crate::services::server_url;
pub use session::UiSnapshot;
use session::{Link, data_path, session_store};
use stage::Stage;

/// The window root: sign-in, cached first paint, then the app.
pub struct Root {
    rt: crate::platform::Io,
    server: String,
    stage: Stage,
    auth: Entity<AuthView>,
    /// Session token of an account that is signing in or being onboarded.
    token: Option<String>,
    /// Workspace created during onboarding (invites and the final connect use it).
    new_workspace: Option<Uuid>,
    /// The running app while "Create workspace" shows (Cancel returns to it).
    parked: Option<Entity<Tracklet>>,
    snapshot: Option<UiSnapshot>,
    /// Links and notification clicks not yet handed to the app.
    opens: external::OpenQueue,
    /// Workspace connections of this run (signing out closes them).
    links: Vec<Link>,
    /// When the server was last asked whether the session still holds.
    session_checked: Option<Instant>,
    /// The server whose sign-in options were last asked for.
    options_of: Option<String>,
    started: Instant,
    painted_once: std::cell::Cell<bool>,
    _subs: Vec<Subscription>,
}

impl Root {
    /// Build the root view; restores a saved session or shows sign-in.
    pub fn new(
        rt: crate::platform::Io,
        started: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let sessions = session_store();
        let saved = sessions.as_ref().and_then(|s| s.load());
        // The server of the last sign-in, which survives signing out.
        let remembered = saved
            .as_ref()
            .map(|s| s.server.clone())
            .or_else(|| sessions.as_ref().and_then(|s| s.last_server()));
        let server = choose_server(
            crate::platform::configured_server(),
            remembered
                .as_deref()
                .filter(|_| crate::services::bundle::is_bundled()),
        );
        let auth = cx.new(|cx| AuthView::new(Step::Landing, false, window, cx));
        auth.update(cx, |a, cx| a.set_server(&server, cx));
        let sub = cx.subscribe_in(
            &auth,
            window,
            |this: &mut Self, _a, ev: &AuthEvent, window, cx| this.on_auth(ev.clone(), window, cx),
        );
        let mut me = Root {
            rt,
            server,
            stage: Stage::Login,
            auth,
            token: None,
            new_workspace: None,
            parked: None,
            snapshot: None,
            opens: Default::default(),
            links: vec![],
            session_checked: None,
            options_of: None,
            started,
            painted_once: std::cell::Cell::new(false),
            _subs: vec![sub],
        };
        // The user may have changed "Reduce motion" while the app was behind.
        me._subs
            .push(cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    ui::motion::follow_system(cx);
                    if let Stage::Ready(app) = &this.stage {
                        app.update(cx, |app, cx| app.window_came_back(cx));
                    }
                }
            }));
        // A waiting invitation follows the sign-in screens (e.g. Back to the Join form).
        me._subs
            .push(cx.observe(&me.auth, |this: &mut Self, _, cx| {
                if matches!(this.stage, Stage::Login) {
                    this.offer_invite(cx);
                    this.ask_sign_in_options(cx);
                }
            }));
        if let Some(s) = saved.filter(|s| s.server == me.server) {
            // Paint the last screen from the local database right away, then connect in the background.
            // A browser opens its database asynchronously: it shows the loading rows instead.
            #[cfg(not(target_family = "wasm"))]
            if let Some(path) = data_path(s.account_id, s.workspace_id)
                && let Ok(mut st) = crate::platform::Store::open(&path, s.workspace_id)
            {
                use sync_client::LocalStore;
                me.snapshot = st
                    .load_ui_snapshot()
                    .ok()
                    .flatten()
                    .and_then(|b| serde_json::from_slice(&b).ok());
                st.close();
            }
            me.stage = Stage::Connecting;
            me.connect(s.token.clone(), Some(s.workspace_id), window, cx);
        } else if let Ok(email) = std::env::var("TRACKLET_EMAIL") {
            me.stage = Stage::Connecting;
            me.dev_login(email, window, cx);
        }
        if matches!(me.stage, Stage::Login) {
            me.ask_sign_in_options(cx);
        }
        me
    }

    pub(super) fn post(
        &self,
        path: &'static str,
        body: serde_json::Value,
    ) -> impl std::future::Future<Output = Result<serde_json::Value, String>> + use<> {
        self.post_as(path, body, None)
    }

    /// JSON POST, optionally with the session token (workspace creation).
    fn post_as(
        &self,
        path: &'static str,
        body: serde_json::Value,
        bearer: Option<String>,
    ) -> impl std::future::Future<Output = Result<serde_json::Value, String>> + use<> {
        let url = format!("{}{path}", self.server);
        let rt = self.rt.clone();
        async move {
            rt.spawn(async move {
                let mut req = reqwest::Client::new()
                    .post(url)
                    .timeout(Duration::from_secs(15))
                    // Sign-in mails are written in the language of this request.
                    .header(reqwest::header::ACCEPT_LANGUAGE, crate::i18n::code())
                    .json(&body);
                if let Some(t) = bearer {
                    req = req.bearer_auth(t);
                }
                let r = req.send().await.map_err(|e| {
                    i18n::fill(
                        i18n::t(i18n::MAC_ONBOARDING_CANNOT_REACH),
                        "error",
                        e.without_url(),
                    )
                })?;
                let status = r.status();
                let ok = status.is_success();
                let j: serde_json::Value = r.json().await.unwrap_or_default();
                if ok {
                    Ok(j)
                } else if status == reqwest::StatusCode::TOO_MANY_REQUESTS
                    && j["error"].as_str().is_none()
                {
                    // A proxy in front of the server may answer without a body.
                    Err(i18n::t(i18n::MAC_ONBOARDING_TOO_MANY_ATTEMPTS).into())
                } else {
                    Err(j["error"].as_str().map(friendly).unwrap_or_else(|| {
                        i18n::t(i18n::MAC_ONBOARDING_THE_SERVER_REJECTED_THE_REQUEST).into()
                    }))
                }
            })
            .await
            .map_err(|e| e.to_string())?
        }
    }

    /// Events from the sign-in / onboarding screens: this is where the network calls live.
    fn on_auth(&mut self, ev: AuthEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            AuthEvent::SetServer(s) => {
                self.server = s.trim_end_matches('/').to_string();
                let server = self.server.clone();
                self.auth.update(cx, |a, cx| a.set_server(&server, cx));
            }
            AuthEvent::SendLink { email } => {
                let mut body = serde_json::json!({ "email": email });
                // The emailed page then offers the browser first.
                if cfg!(target_family = "wasm") {
                    body["client"] = "web".into();
                }
                let f = self.post("/auth/magic-link", body);
                let auth = self.auth.clone();
                cx.spawn_in(window, async move |_this, cx| {
                    let r = f.await;
                    let _ = auth.update_in(cx, |a, window, cx| match r {
                        Ok(_) => a.link_sent(email, window, cx),
                        Err(e) => a.fail(e, cx),
                    });
                })
                .detach();
            }
            AuthEvent::Verify { email, code } => self.verify(
                serde_json::json!({ "email": email, "code": code }),
                window,
                cx,
            ),
            AuthEvent::UseLink { token } => {
                self.verify(serde_json::json!({ "token": token }), window, cx)
            }
            AuthEvent::PeekLink { token } => {
                let f = self.post("/auth/peek", serde_json::json!({ "token": token }));
                let auth = self.auth.clone();
                cx.spawn_in(window, async move |_this, cx| {
                    let email = f.await.and_then(|j| {
                        j["email"].as_str().map(str::to_string).ok_or_else(|| {
                            i18n::t(i18n::MAC_ONBOARDING_UNEXPECTED_ANSWER_FROM_THE_SERVER)
                                .to_string()
                        })
                    });
                    auth.update(cx, |a, cx| a.link_preview(&token, email, cx));
                })
                .detach();
            }
            AuthEvent::DevLogin { email } => self.dev_login(email, window, cx),
            AuthEvent::BrowserSignIn => self.open_browser_sign_in(window, cx),
            AuthEvent::ExchangeGrant { code, verifier } => {
                self.exchange_grant(code, verifier, window, cx)
            }
            AuthEvent::AcceptInvite { code } => self.join_workspace(code, window, cx),
            AuthEvent::Cancel => {
                self.cancel_new_workspace(window, cx);
                // Links opened meanwhile.
                self.deliver_open_requests(window, cx);
            }
            AuthEvent::SignOut => self.sign_out(window, cx),
            AuthEvent::CreateWorkspace {
                name,
                slug,
                team_name,
                team_key,
            } => {
                let token = self.token.clone();
                let f = self.post_as(
                    "/workspaces",
                    serde_json::json!({"name": name, "slug": slug, "team_name": team_name, "team_key": team_key}),
                    token,
                );
                let auth = self.auth.clone();
                cx.spawn_in(window, async move |this, cx| {
                    let r = f.await;
                    let _ = this.update_in(cx, |t, window, cx| match r {
                        Ok(j) => {
                            t.new_workspace = j["id"].as_str().and_then(|s| s.parse().ok());
                            auth.update(cx, |a, cx| a.workspace_created(window, cx));
                        }
                        Err(e) => auth.update(cx, |a, cx| a.fail(e, cx)),
                    });
                })
                .detach();
            }
            AuthEvent::Invite { emails } => {
                let (Some(token), Some(ws)) = (self.token.clone(), self.new_workspace) else {
                    self.auth.update(cx, |a, cx| a.invites_done(window, cx));
                    return;
                };
                let api = crate::api_client::ApiClient::new(self.server.clone(), token, ws);
                let auth = self.auth.clone();
                cx.spawn_in(window, async move |_this, cx| {
                    let mut failed = None;
                    for e in emails {
                        if let Err(err) = api.invite(e.clone(), model::ROLE_MEMBER).await {
                            failed = Some(i18n::fill(
                                &i18n::fill(
                                    i18n::t(i18n::MAC_ONBOARDING_COULD_NOT_INVITE),
                                    "email",
                                    &e,
                                ),
                                "error",
                                &err,
                            ));
                            break;
                        }
                    }
                    let _ = auth.update_in(cx, |a, window, cx| match failed {
                        None => a.invites_done(window, cx),
                        Some(m) => a.fail(m, cx),
                    });
                })
                .detach();
            }
            AuthEvent::Finish => {
                if let Some(token) = self.token.clone() {
                    self.stage = Stage::Connecting;
                    self.connect(token, self.new_workspace, window, cx);
                    cx.notify();
                }
            }
        }
    }

    /// `POST /auth/verify` with a code or a link token.
    fn verify(&mut self, body: serde_json::Value, window: &mut Window, cx: &mut Context<Self>) {
        let f = self.post("/auth/verify", body);
        let auth = self.auth.clone();
        cx.spawn_in(window, async move |this, cx| {
            let r = f.await;
            let _ = this.update_in(cx, |t, window, cx| match r {
                Ok(j) => t.got_session(j, window, cx),
                Err(e) => auth.update(cx, |a, cx| a.fail(e, cx)),
            });
        })
        .detach();
    }

    pub(super) fn dev_login(&mut self, email: String, window: &mut Window, cx: &mut Context<Self>) {
        let f = self.post("/auth/dev-login", serde_json::json!({ "email": email }));
        let auth = self.auth.clone();
        cx.spawn_in(window, async move |this, cx| {
            let r = f.await;
            let _ = this.update_in(cx, |t, window, cx| match r {
                Ok(j) => t.got_session(j, window, cx),
                Err(e) => {
                    t.stage = Stage::Login;
                    auth.update(cx, |a, cx| a.fail(e, cx));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn got_session(&mut self, j: serde_json::Value, window: &mut Window, cx: &mut Context<Self>) {
        let token = j["session_token"].as_str().unwrap_or_default().to_string();
        self.token = Some(token.clone());
        if let Some(sessions) = session_store() {
            sessions.remember_server(&self.server);
        }
        self.stage = Stage::Connecting;
        self.connect(token, None, window, cx);
        cx.notify();
    }
}

/// The server to talk to: the configured one, else `saved` (given by the app bundle only, so a
/// launch from Finder returns to the server signed in to), else the local development server.
fn choose_server(configured: Option<String>, saved: Option<&str>) -> String {
    configured
        .or_else(|| saved.map(str::to_string))
        .map(|s| s.trim_end_matches('/').to_string())
        .unwrap_or_else(|| server_url::DEFAULT_SERVER.into())
}

fn friendly(e: &str) -> String {
    let e = e.trim();
    let mut c = e.chars();
    match c.next() {
        Some(f) => {
            let mut out: String = f.to_uppercase().collect();
            out.push_str(c.as_str());
            if !out.ends_with('.') {
                out.push('.');
            }
            out
        }
        None => i18n::t(i18n::MAC_ONBOARDING_THE_SERVER_REJECTED_THE_REQUEST).into(),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod server_choice_tests {
    use super::choose_server;

    #[test]
    fn configured_server_wins_over_the_saved_session() {
        let saved = Some("https://saved.example");
        assert_eq!(choose_server(Some("http://a/".into()), saved), "http://a");
        assert_eq!(choose_server(None, saved), "https://saved.example");
        assert_eq!(choose_server(None, None), "http://localhost:8080");
    }
}
