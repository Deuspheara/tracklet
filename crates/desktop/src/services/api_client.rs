//! Small HTTP client for the server's account-level endpoints that are not part of sync:
//! invitations, agent creation and personal access tokens (`crates/server/src/auth.rs`); listing
//! and revoking them is in `api_admin.rs`.
//! Requests run on a private tokio runtime so they work from gpui's executor.
use crate::i18n;
use serde_json::{Value, json};
use uuid::Uuid;

/// Where all HTTP calls run (a private tokio runtime on the desktop).
pub(crate) fn rt() -> &'static crate::platform::ApiRuntime {
    crate::platform::api_runtime()
}

/// Why the server said no.
fn refusal(j: &Value) -> String {
    j["error"]
        .as_str()
        .unwrap_or(i18n::t(i18n::MAC_SERVICES_THE_SERVER_REJECTED_THE_REQUEST))
        .to_string()
}

#[derive(Clone, Debug)]
pub struct ApiClient {
    pub base: String,
    token: String,
    pub workspace: Uuid,
}

/// Result of creating a personal token or an agent: the secret is shown once.
#[derive(Clone, Debug)]
pub struct NewToken {
    pub token: String,
    /// The name the server kept (trimmed), when it says.
    pub name: Option<String>,
    #[allow(dead_code)]
    pub agent_id: Option<Uuid>,
}

impl ApiClient {
    /// Client for `base` authenticated with a session token.
    pub fn new(base: impl Into<String>, token: impl Into<String>, workspace: Uuid) -> Self {
        ApiClient {
            base: base.into().trim_end_matches('/').to_string(),
            token: token.into(),
            workspace,
        }
    }

    /// Client reusing the sync handle's server, token and workspace.
    pub fn from_sync(h: &sync_client::runtime::SyncHandle) -> Self {
        let c = h.config();
        ApiClient::new(c.base_url.clone(), c.token.clone(), c.workspace_id)
    }

    pub(crate) async fn call(
        &self,
        method: reqwest::Method,
        path: String,
        body: Option<Value>,
    ) -> Result<Value, String> {
        let wait = std::time::Duration::from_secs(15);
        self.call_within(wait, method, path, body).await
    }

    /// `call` for a request that may take longer to send (a file in the body).
    pub(crate) async fn call_within(
        &self,
        wait: std::time::Duration,
        method: reqwest::Method,
        path: String,
        body: Option<Value>,
    ) -> Result<Value, String> {
        let (status, j) = self.answer(wait, method, path, body).await?;
        if status.is_success() {
            Ok(j)
        } else {
            Err(refusal(&j))
        }
    }

    /// `call` for an address an older server may not have: `Ok(None)` then.
    pub(crate) async fn call_if_known(
        &self,
        method: reqwest::Method,
        path: String,
    ) -> Result<Option<Value>, String> {
        let wait = std::time::Duration::from_secs(15);
        let (status, j) = self.answer(wait, method, path, None).await?;
        match status {
            reqwest::StatusCode::NOT_FOUND => Ok(None),
            s if s.is_success() => Ok(Some(j)),
            _ => Err(refusal(&j)),
        }
    }

    async fn answer(
        &self,
        wait: std::time::Duration,
        method: reqwest::Method,
        path: String,
        body: Option<Value>,
    ) -> Result<(reqwest::StatusCode, Value), String> {
        let url = format!("{}{path}", self.base);
        let token = self.token.clone();
        let handle = rt().handle().clone();
        handle
            .spawn(async move {
                let mut req = reqwest::Client::new()
                    .request(method, url)
                    .bearer_auth(token)
                    // Mails this causes (invitations) are written in the app's language.
                    .header(reqwest::header::ACCEPT_LANGUAGE, crate::i18n::code())
                    .timeout(wait);
                if let Some(b) = body {
                    req = req.json(&b);
                }
                let r = req
                    .send()
                    .await
                    .map_err(|e| format!("cannot reach the server: {e}"))?;
                let status = r.status();
                Ok((status, r.json().await.unwrap_or_default()))
            })
            .await
            .map_err(|e| e.to_string())?
    }

    /// `GET path` as raw bytes (an image the server serves), refused above `limit` bytes.
    pub(crate) async fn bytes(&self, path: String, limit: usize) -> Result<Vec<u8>, String> {
        let url = format!("{}{path}", self.base);
        let token = self.token.clone();
        let handle = rt().handle().clone();
        handle
            .spawn(async move {
                let r = reqwest::Client::new()
                    .get(url)
                    .bearer_auth(token)
                    .timeout(std::time::Duration::from_secs(15))
                    .send()
                    .await
                    .and_then(|r| r.error_for_status())
                    .map_err(|e| format!("cannot load: {e}"))?;
                if r.content_length().is_some_and(|n| n > limit as u64) {
                    return Err("too large".to_string());
                }
                let body = r.bytes().await.map_err(|e| e.to_string())?;
                if body.len() > limit {
                    return Err("too large".to_string());
                }
                Ok(body.to_vec())
            })
            .await
            .map_err(|e| e.to_string())?
    }

    /// `GET /me`: the workspaces of the signed-in account as `(id, slug, name)`.
    pub fn workspaces(
        &self,
    ) -> impl std::future::Future<Output = Result<Vec<(Uuid, String, String)>, String>> + use<>
    {
        let me = self.clone();
        async move {
            let j = me.call(reqwest::Method::GET, "/me".into(), None).await?;
            Ok(j["workspaces"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|w| {
                            Some((
                                w["id"].as_str()?.parse().ok()?,
                                w["slug"].as_str()?.to_string(),
                                w["name"].as_str()?.to_string(),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default())
        }
    }

    /// `POST /workspaces/{id}/invitations`. `role`: ROLE_GUEST / ROLE_MEMBER / ROLE_ADMIN.
    pub fn invite(
        &self,
        email: String,
        role: i64,
    ) -> impl std::future::Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            me.call(
                reqwest::Method::POST,
                format!("/workspaces/{}/invitations", me.workspace),
                Some(json!({ "email": email, "role": role })),
            )
            .await
            .map(|_| ())
        }
    }

    /// `POST /workspaces/{id}/tokens` (personal access token; interactive sessions only).
    pub fn create_token(
        &self,
        name: String,
        scopes: String,
    ) -> impl std::future::Future<Output = Result<NewToken, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me
                .call(
                    reqwest::Method::POST,
                    format!("/workspaces/{}/tokens", me.workspace),
                    Some(json!({ "name": name, "scopes": scopes })),
                )
                .await?;
            Ok(NewToken {
                token: j["token"].as_str().unwrap_or_default().to_string(),
                name: j["name"].as_str().map(str::to_string),
                agent_id: None,
            })
        }
    }

    /// `POST /workspaces/{id}/agents`: an agent user in `teams` plus its scoped token. An agent
    /// reads only the teams it is in.
    pub fn create_agent(
        &self,
        name: String,
        scopes: String,
        teams: Vec<Uuid>,
    ) -> impl std::future::Future<Output = Result<NewToken, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me
                .call(
                    reqwest::Method::POST,
                    format!("/workspaces/{}/agents", me.workspace),
                    Some(json!({ "name": name, "scopes": scopes, "team_ids": teams })),
                )
                .await?;
            Ok(NewToken {
                token: j["token"].as_str().unwrap_or_default().to_string(),
                name: j["name"].as_str().map(str::to_string),
                agent_id: j["agent_id"].as_str().and_then(|s| s.parse().ok()),
            })
        }
    }

    /// `POST /api/attachments/presign`: a presigned PUT url for a new attachment on `issue`.
    pub fn presign_upload(
        &self,
        issue: Uuid,
        filename: String,
        size: i64,
        content_type: String,
    ) -> impl std::future::Future<Output = Result<Presigned, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me
                .call(
                    reqwest::Method::POST,
                    "/api/attachments/presign".into(),
                    Some(json!({
                        "workspace": me.workspace, "issue_id": issue, "filename": filename,
                        "size": size, "content_type": content_type,
                    })),
                )
                .await?;
            Ok(Presigned {
                url: j["url"].as_str().unwrap_or_default().to_string(),
                s3_key: j["s3_key"].as_str().unwrap_or_default().to_string(),
                team_id: j["team_id"].as_str().and_then(|s| s.parse().ok()),
            })
        }
    }

    /// `GET /api/attachments/{id}/url`: a short-lived presigned download url.
    pub fn attachment_url(
        &self,
        id: Uuid,
    ) -> impl std::future::Future<Output = Result<String, String>> + use<> {
        let me = self.clone();
        async move {
            let j = me
                .call(
                    reqwest::Method::GET,
                    format!("/api/attachments/{id}/url?workspace={}", me.workspace),
                    None,
                )
                .await?;
            Ok(j["url"].as_str().unwrap_or_default().to_string())
        }
    }
}

/// Result of `presign_upload`.
#[derive(Clone, Debug)]
pub struct Presigned {
    pub url: String,
    pub s3_key: String,
    pub team_id: Option<Uuid>,
}
