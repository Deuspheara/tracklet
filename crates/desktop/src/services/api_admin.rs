//! Account administration endpoints (`crates/server/src/admin.rs`): pending invitations and API /
//! agent tokens, plus accepting an invitation code.
//!
//! Owns: `PendingInvite`, `ApiTokenInfo` and the matching `ApiClient` methods. Nothing here ever
//! receives a stored secret; only `invitation_link` returns a freshly issued one.
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::{Value, json};
use std::future::Future;
use uuid::Uuid;

/// An invitation that can still be accepted. Times are unix milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingInvite {
    pub id: Uuid,
    pub email: String,
    pub role: i64,
    pub created_at: i64,
    pub expires_at: i64,
    pub invited_by: Option<String>,
}

/// A personal or agent token as listed by the server (never the secret).
#[derive(Clone, Debug, PartialEq)]
pub struct ApiTokenInfo {
    pub id: Uuid,
    pub name: String,
    pub agent: bool,
    pub scopes: String,
    /// Account name the token acts as.
    pub owner: String,
    /// The agent an agent token acts as, and its current name; `None` for a personal token.
    pub agent_id: Option<Uuid>,
    pub agent_name: Option<String>,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
}

fn rows<T>(j: &Value, key: &str, parse: impl Fn(&Value) -> Option<T>) -> Result<Vec<T>, String> {
    let list = j[key]
        .as_array()
        .ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).to_string())?;
    Ok(list.iter().filter_map(parse).collect())
}

fn id_of(v: &Value) -> Option<Uuid> {
    v.as_str()?.parse().ok()
}

fn parse_invite(v: &Value) -> Option<PendingInvite> {
    Some(PendingInvite {
        id: id_of(&v["id"])?,
        email: v["email"].as_str()?.into(),
        role: v["role"].as_i64()?,
        created_at: v["created_at"].as_i64()?,
        expires_at: v["expires_at"].as_i64()?,
        invited_by: v["invited_by"].as_str().map(Into::into),
    })
}

fn parse_token(v: &Value) -> Option<ApiTokenInfo> {
    Some(ApiTokenInfo {
        id: id_of(&v["id"])?,
        name: v["name"].as_str()?.into(),
        agent: v["kind"].as_str()? == "agent",
        scopes: v["scopes"].as_str()?.into(),
        owner: v["owner"].as_str().unwrap_or_default().into(),
        agent_id: id_of(&v["agent_id"]),
        agent_name: v["agent_name"].as_str().map(Into::into),
        created_at: v["created_at"].as_i64()?,
        last_used_at: v["last_used_at"].as_i64(),
    })
}

impl ApiClient {
    fn in_workspace(&self, tail: &str) -> String {
        format!("/workspaces/{}/{tail}", self.workspace)
    }

    /// `GET /workspaces/{id}/invitations` (admins only).
    pub fn invitations(&self) -> impl Future<Output = Result<Vec<PendingInvite>, String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.in_workspace("invitations");
            let j = me.call(Method::GET, path, None).await?;
            rows(&j, "invitations", parse_invite)
        }
    }

    /// `DELETE /workspaces/{id}/invitations/{invite}`.
    pub fn revoke_invitation(&self, id: Uuid) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.in_workspace(&format!("invitations/{id}"));
            me.call(Method::DELETE, path, None).await.map(|_| ())
        }
    }

    /// `POST .../invitations/{invite}/link`: a new link; the earlier code stops working.
    pub fn invitation_link(
        &self,
        id: Uuid,
    ) -> impl Future<Output = Result<String, String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.in_workspace(&format!("invitations/{id}/link"));
            let j = me.call(Method::POST, path, Some(json!({}))).await?;
            j["link"]
                .as_str()
                .map(Into::into)
                .ok_or_else(|| i18n::t(i18n::MAC_SERVICES_THE_SERVER_SENT_NO_LINK).into())
        }
    }

    /// `POST /invitations/accept`: join the workspace the code belongs to and return its id.
    pub fn accept_invitation(
        &self,
        code: String,
    ) -> impl Future<Output = Result<Uuid, String>> + use<> {
        let me = self.clone();
        async move {
            let body = json!({ "token": code });
            let j = me
                .call(Method::POST, "/invitations/accept".into(), Some(body))
                .await?;
            id_of(&j["workspace_id"])
                .ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `GET /workspaces/{id}/tokens`.
    pub fn tokens(&self) -> impl Future<Output = Result<Vec<ApiTokenInfo>, String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.in_workspace("tokens");
            let j = me.call(Method::GET, path, None).await?;
            rows(&j, "tokens", parse_token)
        }
    }

    /// `PATCH /workspaces/{id}/agents/{agent}`: the agent's new name, as the server kept it.
    pub fn rename_agent(
        &self,
        agent: Uuid,
        name: String,
    ) -> impl Future<Output = Result<String, String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.in_workspace(&format!("agents/{agent}"));
            let j = me
                .call(Method::PATCH, path, Some(json!({ "name": name })))
                .await?;
            j["name"]
                .as_str()
                .map(Into::into)
                .ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `DELETE /workspaces/{id}/tokens/{token}`.
    pub fn revoke_token(&self, id: Uuid) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let path = me.in_workspace(&format!("tokens/{id}"));
            me.call(Method::DELETE, path, None).await.map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_server_rows_and_rejects_other_answers() {
        let id = Uuid::from_u128(5);
        let j = json!({"tokens": [{
            "id": id, "name": "bot", "kind": "agent", "scopes": "read", "owner": "bot",
            "created_at": 10, "last_used_at": null,
        }]});
        let t = rows(&j, "tokens", parse_token).unwrap();
        assert!(t[0].agent && t[0].last_used_at.is_none());
        assert_eq!(t[0].id, id);
        assert_eq!((t[0].agent_id, t[0].agent_name.as_deref()), (None, None));
        // A server that names the agent: its id and its name now, whatever the key is called.
        let agent = Uuid::from_u128(6);
        let j = json!({"tokens": [{
            "id": id, "name": "Claude Code", "kind": "agent", "scopes": "read", "owner": "x",
            "created_at": 10, "agent_id": agent, "agent_name": "HomeControl App",
        }]});
        let t = rows(&j, "tokens", parse_token).unwrap();
        assert_eq!(t[0].agent_id, Some(agent));
        assert_eq!(t[0].agent_name.as_deref(), Some("HomeControl App"));
        let j = json!({"invitations": [{
            "id": id, "email": "a@b.c", "role": 1, "team_id": null,
            "created_at": 1, "expires_at": 2, "invited_by": null,
        }]});
        assert_eq!(rows(&j, "invitations", parse_invite).unwrap().len(), 1);
        assert!(rows(&Value::Null, "tokens", parse_token).is_err());
    }
}
