//! Starting without the server: what the server answers at startup, and the saved session's local
//! copy that opens when it does not answer. Only a server that says the session has ended sends a
//! computer that already holds the data back to sign-in; the sync connection reconnects by itself.
//!
//! Owns: `Me`, `ask_me`, `local_copy`, `PATIENT`, `QUICK`.
//! Entry points: `Root::connect`. Depends on: `session` (saved session, local data paths).
use super::session::{data_dir, session_store};
use crate::i18n;
use std::time::Duration;
use uuid::Uuid;

/// How long to wait for the server when there is nothing to show without it.
pub(super) const PATIENT: Duration = Duration::from_secs(15);
/// How long to wait when the local copy can open instead.
pub(super) const QUICK: Duration = Duration::from_secs(3);

/// The server's answer to `GET /me`.
pub(super) enum Me {
    Answer(serde_json::Value),
    /// The server no longer accepts the session.
    Expired,
    /// No usable answer: no network, a stopped server, a proxy's error page.
    Unreachable(String),
}

pub(super) async fn ask_me(server: &str, token: &str, wait: Duration) -> Me {
    let asked = reqwest::Client::new()
        .get(format!("{server}/me"))
        .bearer_auth(token)
        .timeout(wait)
        .send()
        .await;
    let answer = match asked {
        Ok(a) if a.status() == reqwest::StatusCode::UNAUTHORIZED => return Me::Expired,
        Ok(a) if a.status().is_success() => a,
        Ok(a) => return Me::Unreachable(format!("cannot reach the server: {}", a.status())),
        Err(e) => return Me::Unreachable(format!("cannot reach the server: {e}")),
    };
    match answer.json::<serde_json::Value>().await {
        Ok(me) if me["id"].is_string() => Me::Answer(me),
        _ => Me::Unreachable(i18n::t(i18n::MAC_MENU_THE_SERVER_DID_NOT_ANSWER_AS).into()),
    }
}

/// `(account, workspace)` of the local database that can open without the server: the saved session
/// is the one connecting, and this computer holds `workspace` (the saved one when `None`).
pub(super) fn local_copy(
    server: &str,
    token: &str,
    workspace: Option<Uuid>,
) -> Option<(Uuid, Uuid)> {
    let saved = session_store()?.load()?;
    if saved.server != server || saved.token != token {
        return None;
    }
    let workspace = workspace.unwrap_or(saved.workspace_id);
    let file = format!("{}-{workspace}.sqlite", saved.account_id);
    crate::platform::fs::is_file(&data_dir()?.join(file)).then_some((saved.account_id, workspace))
}
