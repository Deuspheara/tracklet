//! Issues from email (TRK-183): each team may have an address, and a mail to it from one of the
//! team's members becomes an issue, written as that person. A reply to a notification mail about
//! one issue becomes a comment, written as the person the mail went to.
//!
//! The mail provider (`deploy/README.md`, "Issues from email") posts each raw mail to
//! `POST /webhooks/inbound-mail`, signed with `INBOUND_MAIL_SECRET`: the hex HMAC-SHA256 of
//! `{timestamp}.{recipient}.{raw mail}` in `x-tracklet-signature`, the Unix time in
//! `x-tracklet-timestamp` (at most five minutes off), the envelope recipient in
//! `x-tracklet-recipient`. Then, in order: one mail is acted on once (its Message-ID); a program's
//! mail, one from this server or one the receiving mail server did not vouch for (`parse`) is
//! dropped; senders and teams are rate-limited; the sender must be a member whose rights allow
//! it, checked now by the engine like any of their writes. Nothing is ever answered to the
//! sender (a forged sender would receive it), and neither the mail nor its sender is kept.
//! Off unless `INBOUND_DOMAIN`, `INBOUND_MAIL_SECRET` and `INBOUND_MAIL_AUTHSERV` are set.
//! Owns: `webhook_routes`, `admin_routes`, `reply_address`, `prune`. Tables:
//! `inbound_addresses`, `inbound_reply_tokens`, `inbound_mails`.
//! Not allowed: answering mail, or writing as anyone but the sender.
pub mod parse;

use crate::admin::require_admin;
use crate::config::InboundMailConfig;
use crate::{api, error::*, state::*, throttle, throttle::ClientIp};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use hmac::{Hmac, KeyInit, Mac};
use model::ModelKind;
use parse::Inbound;
use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use sync_server::Store;
use uuid::Uuid;

/// The largest raw mail read.
const MAX_MAIL: usize = 10 * 1024 * 1024;
/// Longest wait for the provider to send a mail's bytes.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// How far a request's timestamp may be from the server's clock.
const WINDOW_SECS: i64 = 5 * 60;
/// Mails acted on per sender, and per team, in an hour.
const PER_SENDER: u32 = 20;
const PER_TEAM: u32 = 100;
/// Longest issue title, in characters.
const MAX_TITLE: usize = 250;
/// How long a notification mail's reply address works.
const REPLY_DAYS: i32 = 90;
/// How long an outcome is kept.
const KEEP_DAYS: i32 = 30;
/// The local part of a reply address: `reply+<token>`.
const REPLY_PREFIX: &str = "reply+";

pub fn webhook_routes() -> Router<AppState> {
    Router::new().route("/webhooks/inbound-mail", post(receive))
}

pub fn admin_routes() -> Router<AppState> {
    Router::new().route(
        "/workspaces/{ws}/teams/{team}/inbound-address",
        get(show).post(rotate).delete(remove),
    )
}

fn refuse(status: StatusCode, why: &str) -> Response {
    (status, why.to_string()).into_response()
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Random lowercase letters and digits 2 to 7 (base32), `n` of them: case-proof in an address.
fn random_text(n: usize) -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut out = String::with_capacity(n);
    while out.len() < n {
        for b in Uuid::new_v4().as_bytes() {
            if out.len() < n {
                out.push(ALPHABET[usize::from(b & 31)] as char);
            }
        }
    }
    out
}

/// The signature a provider sends for `raw` to `recipient` at `timestamp`.
pub fn signature(secret: &str, timestamp: &str, recipient: &str, raw: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(recipient.as_bytes());
    mac.update(b".");
    mac.update(raw);
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..64)
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

/// Whether the request is the provider's, at `now`.
fn signed(
    cfg: &InboundMailConfig,
    headers: &HeaderMap,
    raw: &[u8],
    now: i64,
) -> Result<(), &'static str> {
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let (Some(timestamp), Some(recipient), Some(sent)) = (
        text("x-tracklet-timestamp"),
        text("x-tracklet-recipient"),
        text("x-tracklet-signature"),
    ) else {
        return Err("the request is not signed");
    };
    let at = timestamp
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| timestamp.parse::<i64>().ok())
        .flatten()
        .filter(|_| (1..=12).contains(&timestamp.len()))
        .ok_or("the request's time is not a time")?;
    if (now - at).abs() > WINDOW_SECS {
        return Err("the request is too old or from the future");
    }
    let given = from_hex(sent).ok_or("the signature is not hexadecimal")?;
    let mut mac = Hmac::<Sha256>::new_from_slice(cfg.secret.as_bytes()).expect("any key length");
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(recipient.as_bytes());
    mac.update(b".");
    mac.update(raw);
    // `verify_slice` compares in constant time.
    mac.verify_slice(&given)
        .map_err(|_| "the signature does not match")
}

/// Where a mail to `recipient` goes.
#[derive(Debug, PartialEq, Eq)]
enum Destination {
    Team(String),
    Reply(String),
}

fn destination(cfg: &InboundMailConfig, recipient: &str) -> Option<Destination> {
    let recipient = recipient
        .trim()
        .trim_matches(['<', '>'])
        .to_ascii_lowercase();
    let (local, domain) = recipient.rsplit_once('@')?;
    if domain != cfg.domain || local.is_empty() || local.len() > 64 {
        return None;
    }
    Some(match local.strip_prefix(REPLY_PREFIX) {
        Some(token) => Destination::Reply(token.to_string()),
        None => Destination::Team(local.to_string()),
    })
}

/// What became of one mail; what is kept of it, and what the provider is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Created,
    Commented,
    Duplicate,
    Unreadable,
    UnknownAddress,
    Automatic,
    FromThisServer,
    NotAuthenticated,
    RateLimited,
    NotAMember,
    Empty,
    Refused,
}

impl Outcome {
    fn name(self) -> &'static str {
        match self {
            Outcome::Created => "created",
            Outcome::Commented => "commented",
            Outcome::Duplicate => "duplicate",
            Outcome::Unreadable => "unreadable",
            Outcome::UnknownAddress => "unknown_address",
            Outcome::Automatic => "automatic",
            Outcome::FromThisServer => "from_this_server",
            Outcome::NotAuthenticated => "not_authenticated",
            Outcome::RateLimited => "rate_limited",
            Outcome::NotAMember => "not_a_member",
            Outcome::Empty => "empty",
            Outcome::Refused => "refused",
        }
    }
}

/// `POST /webhooks/inbound-mail`: one raw mail from the provider.
async fn receive(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let Some(cfg) = st.cfg.inbound_mail.clone() else {
        return refuse(
            StatusCode::NOT_FOUND,
            "issues from email are not set up here",
        );
    };
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|l| l.parse::<usize>().ok());
    if declared.is_some_and(|l| l > MAX_MAIL) {
        return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large");
    }
    let Some(mut slot) = st.webhooks.slot(Some(&address)) else {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "busy");
    };
    let raw: Bytes =
        match tokio::time::timeout(READ_TIMEOUT, axum::body::to_bytes(body, MAX_MAIL)).await {
            Ok(Ok(b)) => b,
            Ok(Err(_)) => return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large"),
            Err(_) => return refuse(StatusCode::REQUEST_TIMEOUT, "too slow"),
        };
    if let Err(why) = signed(&cfg, &headers, &raw, now_secs()) {
        let _ =
            crate::integrations::alerts::note(&st.pg, crate::integrations::alerts::BAD_SIGNATURE)
                .await;
        return refuse(StatusCode::UNAUTHORIZED, why);
    }
    slot.proven();
    let recipient = headers
        .get("x-tracklet-recipient")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let outcome = match handle(&st, &cfg, recipient, &raw).await {
        Ok(o) => o,
        Err(e) => {
            // Kept for the provider to send again.
            tracing::warn!(error = %e.1, "an inbound mail could not be handled");
            return refuse(StatusCode::SERVICE_UNAVAILABLE, "try again later");
        }
    };
    tracing::info!(outcome = outcome.name(), "inbound mail");
    Json(json!({ "outcome": outcome.name() })).into_response()
}

/// Where the mail goes, once it is known: the workspace, and the team or the reply's issue and
/// person.
enum Target {
    Team { ws: Uuid, team: Uuid },
    Reply { ws: Uuid, issue: Uuid, user: Uuid },
}

impl Target {
    fn ws(&self) -> Uuid {
        match self {
            Target::Team { ws, .. } | Target::Reply { ws, .. } => *ws,
        }
    }
}

async fn handle(
    st: &AppState,
    cfg: &InboundMailConfig,
    recipient: &str,
    raw: &[u8],
) -> ApiResult<Outcome> {
    let Some(mail) = parse::read(raw, &cfg.authserv) else {
        return Ok(Outcome::Unreadable);
    };
    let target = match destination(cfg, recipient) {
        Some(Destination::Team(local)) => sqlx::query!(
            "SELECT workspace_id, team_id FROM inbound_addresses WHERE local_part = $1",
            local
        )
        .fetch_optional(&st.pg)
        .await?
        .map(|r| Target::Team {
            ws: r.workspace_id,
            team: r.team_id,
        }),
        Some(Destination::Reply(token)) => sqlx::query!(
            "SELECT workspace_id, issue_id, user_id FROM inbound_reply_tokens
             WHERE token_hash = $1 AND expires_at > now()",
            Sha256::digest(token.as_bytes()).to_vec()
        )
        .fetch_optional(&st.pg)
        .await?
        .map(|r| Target::Reply {
            ws: r.workspace_id,
            issue: r.issue_id,
            user: r.user_id,
        }),
        None => None,
    };
    let Some(target) = target else {
        return Ok(Outcome::UnknownAddress);
    };
    let team = match &target {
        Target::Team { team, .. } => Some(*team),
        Target::Reply { .. } => None,
    };
    let key = mail_key(&target, &mail, raw);
    let first = sqlx::query!(
        "INSERT INTO inbound_mails (message_hash, workspace_id, team_id, outcome)
         VALUES ($1, $2, $3, 'received') ON CONFLICT DO NOTHING",
        key,
        target.ws(),
        team
    )
    .execute(&st.pg)
    .await?
    .rows_affected()
        == 1;
    if !first {
        return Ok(Outcome::Duplicate);
    }
    let outcome = act(st, cfg, &mail, &target).await;
    let outcome = match outcome {
        Ok(o) => o,
        Err(e) => {
            // Let the provider's next attempt run it again.
            sqlx::query!("DELETE FROM inbound_mails WHERE message_hash = $1", key)
                .execute(&st.pg)
                .await?;
            return Err(e);
        }
    };
    sqlx::query!(
        "UPDATE inbound_mails SET outcome = $2 WHERE message_hash = $1",
        key,
        outcome.name()
    )
    .execute(&st.pg)
    .await?;
    Ok(outcome)
}

/// What makes a mail the same mail again: its Message-ID (else its bytes) for one place (a team,
/// or one reply address), from one sender, vouched for or not. So a mail sent to two teams makes
/// an issue in each, and an unvouched copy reusing a real mail's Message-ID cannot block it.
fn mail_key(target: &Target, mail: &Inbound, raw: &[u8]) -> Vec<u8> {
    let place = match target {
        Target::Team { team, .. } => format!("team:{team}"),
        Target::Reply { issue, user, .. } => format!("reply:{issue}:{user}"),
    };
    let id = Sha256::digest(mail.message_id.as_deref().map_or(raw, str::as_bytes));
    let mut h = Sha256::new();
    for part in [place.as_bytes(), mail.from.as_bytes(), &id[..]] {
        h.update((part.len() as u64).to_be_bytes());
        h.update(part);
    }
    h.update([u8::from(mail.authenticated)]);
    h.finalize().to_vec()
}

/// The address of this server's own mail (`SMTP_FROM`), lowercase.
fn own_address(st: &AppState) -> Option<String> {
    let from: lettre::message::Mailbox = st.cfg.smtp.from.parse().ok()?;
    Some(from.email.to_string().to_ascii_lowercase())
}

async fn act(
    st: &AppState,
    cfg: &InboundMailConfig,
    mail: &Inbound,
    target: &Target,
) -> ApiResult<Outcome> {
    if mail.automatic {
        return Ok(Outcome::Automatic);
    }
    let sender_domain = mail.from.rsplit_once('@').map_or("", |(_, d)| d);
    if Some(&mail.from) == own_address(st).as_ref() || sender_domain == cfg.domain {
        return Ok(Outcome::FromThisServer);
    }
    if !mail.authenticated {
        return Ok(Outcome::NotAuthenticated);
    }
    let limited = |e: ApiError| e.0 == StatusCode::TOO_MANY_REQUESTS;
    let sender_key = hex(&Sha256::digest(mail.from.as_bytes()));
    if let Err(e) = throttle::allow_per(
        st,
        &format!("inbound:sender:{sender_key}"),
        PER_SENDER,
        3600,
    )
    .await
    {
        return if limited(e) {
            Ok(Outcome::RateLimited)
        } else {
            Err(ApiError::internal("throttle"))
        };
    }
    let ws = target.ws();
    let place = match target {
        Target::Team { team, .. } => *team,
        Target::Reply { issue, .. } => *issue,
    };
    if let Err(e) = throttle::allow_per(st, &format!("inbound:place:{place}"), PER_TEAM, 3600).await
    {
        return if limited(e) {
            Ok(Outcome::RateLimited)
        } else {
            Err(ApiError::internal("throttle"))
        };
    }
    // A person, not an agent, of this workspace, by their verified address.
    let account = sqlx::query_scalar!(
        "SELECT a.id FROM accounts a JOIN workspace_members m ON m.account_id = a.id
         WHERE m.workspace_id = $1 AND lower(a.email) = $2 AND a.kind = 0",
        ws,
        mail.from
    )
    .fetch_optional(&st.pg)
    .await?;
    let Some(account) = account else {
        return Ok(Outcome::NotAMember);
    };
    let ctx = sync_server::AuthCtx {
        user_id: account,
        workspace_id: ws,
        scopes: sync_server::Scopes::FULL,
        system: false,
        token: None,
    };
    let v = api::view(st, &ctx).await?;
    match target {
        Target::Team { team, .. } => {
            // A team they read now.
            if v.get(ModelKind::Team, *team).is_none() {
                return Ok(Outcome::NotAMember);
            }
            let text = parse::clip(mail.text.trim(), parse::MAX_TEXT);
            let title = title_of(&mail.subject, text);
            let mut description = text.to_string();
            if mail.attachments > 0 {
                let s = if mail.attachments == 1 { "" } else { "s" };
                description.push_str(&format!(
                    "\n\n_{} attachment{s} not imported._",
                    mail.attachments
                ));
            }
            description.push_str("\n\n_Sent by email._");
            let new: api::NewIssue = serde_json::from_value(json!({
                "team": team.to_string(), "title": title, "description": description,
            }))
            .map_err(|_| ApiError::internal("issue"))?;
            match api::create_in(st, &ctx, &v, new, account).await {
                Ok(_) => Ok(Outcome::Created),
                Err(e) if e.0.is_client_error() => Ok(Outcome::Refused),
                Err(e) => Err(e),
            }
        }
        Target::Reply { issue, user, .. } => {
            // Only the person the notification went to.
            if *user != account {
                return Ok(Outcome::NotAMember);
            }
            let Some(row) = v.get(ModelKind::Issue, *issue).cloned() else {
                return Ok(Outcome::NotAMember);
            };
            let words = parse::trim_reply(&mail.text);
            let words = parse::clip(&words, parse::MAX_TEXT);
            if words.is_empty() {
                return Ok(Outcome::Empty);
            }
            match api::comment_in(st, &ctx, &row, words).await {
                Ok(_) => Ok(Outcome::Commented),
                Err(e) if e.0.is_client_error() => Ok(Outcome::Refused),
                Err(e) => Err(e),
            }
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// An issue's title from a mail: its subject, else its first line, on one line.
fn title_of(subject: &str, text: &str) -> String {
    let line = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let from_subject = line(subject);
    let title = if from_subject.is_empty() {
        line(text.lines().find(|l| !l.trim().is_empty()).unwrap_or(""))
    } else {
        from_subject
    };
    let title: String = title.chars().take(MAX_TITLE).collect();
    if title.is_empty() {
        "(no subject)".into()
    } else {
        title
    }
}

/// The `Reply-To` of a notification mail to `user` about `issue` alone: replying comments as
/// them. `None` when issues from email are off.
pub async fn reply_address(
    st: &AppState,
    ws: Uuid,
    issue: Uuid,
    user: Uuid,
) -> sqlx::Result<Option<String>> {
    let Some(cfg) = &st.cfg.inbound_mail else {
        return Ok(None);
    };
    // A new token for each mail: only its hash is kept, so an old one cannot be given out again.
    let token = random_text(24);
    sqlx::query!(
        "INSERT INTO inbound_reply_tokens (token_hash, workspace_id, issue_id, user_id, expires_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(days => $5))",
        Sha256::digest(token.as_bytes()).to_vec(),
        ws,
        issue,
        user,
        REPLY_DAYS
    )
    .execute(&st.pg)
    .await?;
    Ok(Some(format!("{REPLY_PREFIX}{token}@{}", cfg.domain)))
}

/// Forget outcomes and reply addresses past their time.
pub async fn prune(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM inbound_mails WHERE received_at < now() - make_interval(days => $1)",
        KEEP_DAYS
    )
    .execute(pg)
    .await?;
    sqlx::query!("DELETE FROM inbound_reply_tokens WHERE expires_at < now()")
        .execute(pg)
        .await?;
    Ok(())
}

/// What a team's admins see of its address.
async fn shown(st: &AppState, ws: Uuid, team: Uuid) -> ApiResult<J> {
    let Some(cfg) = &st.cfg.inbound_mail else {
        return Ok(json!({ "enabled": false, "address": null, "refused_last_30_days": 0 }));
    };
    let local = sqlx::query_scalar!(
        "SELECT local_part FROM inbound_addresses WHERE workspace_id = $1 AND team_id = $2",
        ws,
        team
    )
    .fetch_optional(&st.pg)
    .await?;
    let refused = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM inbound_mails
           WHERE workspace_id = $1 AND team_id = $2 AND outcome NOT IN ('created', 'duplicate')"#,
        ws,
        team
    )
    .fetch_one(&st.pg)
    .await?;
    Ok(json!({
        "enabled": true,
        "address": local.map(|l| format!("{l}@{}", cfg.domain)),
        "refused_last_30_days": refused,
    }))
}

async fn the_team(st: &AppState, ws: Uuid, team: Uuid) -> ApiResult<model::Row> {
    st.store
        .get(ws, ModelKind::Team, team)
        .await?
        .ok_or_else(|| ApiError::not_found("team not found"))
}

/// `GET /workspaces/{ws}/teams/{team}/inbound-address`: the team's address, if any (admins).
async fn show(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, team)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, false).await?;
    the_team(&st, ws, team).await?;
    Ok(Json(shown(&st, ws, team).await?))
}

/// `POST /workspaces/{ws}/teams/{team}/inbound-address`: a new address; the old one stops working.
async fn rotate(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, team)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, true).await?;
    if st.cfg.inbound_mail.is_none() {
        return Err(ApiError::not_found(
            "issues from email are not set up on this server",
        ));
    }
    let row = the_team(&st, ws, team).await?;
    let key: String = row
        .str("key")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(12)
        .collect::<String>()
        .to_ascii_lowercase();
    let local = format!(
        "{}{}{}",
        key,
        if key.is_empty() { "" } else { "-" },
        random_text(12)
    );
    sqlx::query!(
        "INSERT INTO inbound_addresses (team_id, workspace_id, local_part) VALUES ($1, $2, $3)
         ON CONFLICT (team_id) DO UPDATE SET local_part = EXCLUDED.local_part, created_at = now()",
        team,
        ws,
        local
    )
    .execute(&st.pg)
    .await?;
    Ok(Json(shown(&st, ws, team).await?))
}

/// `DELETE /workspaces/{ws}/teams/{team}/inbound-address`: mail to the team is no longer taken.
async fn remove(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, team)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, true).await?;
    sqlx::query!(
        "DELETE FROM inbound_addresses WHERE workspace_id = $1 AND team_id = $2",
        ws,
        team
    )
    .execute(&st.pg)
    .await?;
    Ok(Json(shown(&st, ws, team).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> InboundMailConfig {
        InboundMailConfig {
            domain: "in.tracklet.test".into(),
            secret: "s".repeat(40),
            authserv: "mx.inbound.test".into(),
        }
    }

    #[test]
    fn destination_reads_team_and_reply_addresses_of_this_domain_only() {
        let c = cfg();
        assert_eq!(
            destination(&c, "ENG-abc@IN.tracklet.test"),
            Some(Destination::Team("eng-abc".into()))
        );
        assert_eq!(
            destination(&c, "<reply+tok@in.tracklet.test>"),
            Some(Destination::Reply("tok".into()))
        );
        assert_eq!(destination(&c, "eng-abc@evil.test"), None);
        assert_eq!(destination(&c, "eng-abc@tracklet.test"), None);
        assert_eq!(destination(&c, "@in.tracklet.test"), None);
        assert_eq!(destination(&c, "nobody"), None);
    }

    #[test]
    fn signed_requires_a_fresh_matching_signature() {
        let c = cfg();
        let raw = b"From: a@b.test\r\n\r\nHi";
        let at = 1_800_000_000;
        let headers = |ts: i64, to: &str, sig: &str| {
            let mut h = HeaderMap::new();
            h.insert("x-tracklet-timestamp", ts.to_string().parse().unwrap());
            h.insert("x-tracklet-recipient", to.parse().unwrap());
            h.insert("x-tracklet-signature", sig.parse().unwrap());
            h
        };
        let good = signature(&c.secret, &at.to_string(), "eng@in.tracklet.test", raw);
        assert_eq!(
            signed(
                &c,
                &headers(at, "eng@in.tracklet.test", &good),
                raw,
                at + 10
            ),
            Ok(())
        );
        // Another recipient, other bytes, another secret, too old.
        assert!(signed(&c, &headers(at, "ops@in.tracklet.test", &good), raw, at).is_err());
        assert!(
            signed(
                &c,
                &headers(at, "eng@in.tracklet.test", &good),
                b"other",
                at
            )
            .is_err()
        );
        let other = signature(
            "another secret",
            &at.to_string(),
            "eng@in.tracklet.test",
            raw,
        );
        assert!(signed(&c, &headers(at, "eng@in.tracklet.test", &other), raw, at).is_err());
        assert!(
            signed(
                &c,
                &headers(at, "eng@in.tracklet.test", &good),
                raw,
                at + WINDOW_SECS + 1
            )
            .is_err()
        );
        assert!(signed(&c, &HeaderMap::new(), raw, at).is_err());
    }

    #[test]
    fn title_of_takes_the_subject_or_the_first_line() {
        assert_eq!(title_of("  Login\r\n broken ", "x"), "Login broken");
        assert_eq!(title_of("", "\n\nFirst line\nSecond"), "First line");
        assert_eq!(title_of("", ""), "(no subject)");
        assert_eq!(title_of(&"é".repeat(400), "").chars().count(), MAX_TITLE);
    }

    #[test]
    fn a_mail_is_the_same_only_for_one_place_sender_and_verdict() {
        let mail = |from: &str, authenticated: bool| Inbound {
            from: from.into(),
            subject: String::new(),
            text: String::new(),
            message_id: Some("m1@acme.test".into()),
            attachments: 0,
            automatic: false,
            authenticated,
        };
        let ws = Uuid::now_v7();
        let team = |team| Target::Team { ws, team };
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        let ada = mail("ada@acme.test", true);
        let key = mail_key(&team(a), &ada, b"raw");
        assert_eq!(
            key,
            mail_key(&team(a), &ada, b"other bytes"),
            "the Message-ID decides"
        );
        assert_ne!(key, mail_key(&team(b), &ada, b"raw"), "another team");
        assert_ne!(
            key,
            mail_key(&team(a), &mail("ada@acme.test", false), b"raw"),
            "unvouched"
        );
        assert_ne!(
            key,
            mail_key(&team(a), &mail("eve@else.test", true), b"raw"),
            "another sender"
        );
        let reply = Target::Reply {
            ws,
            issue: a,
            user: b,
        };
        assert_ne!(key, mail_key(&reply, &ada, b"raw"));
        let no_id = Inbound {
            message_id: None,
            ..mail("ada@acme.test", true)
        };
        assert_ne!(
            mail_key(&team(a), &no_id, b"one"),
            mail_key(&team(a), &no_id, b"two")
        );
    }

    #[test]
    fn random_text_is_lowercase_base32() {
        let t = random_text(24);
        assert_eq!(t.len(), 24);
        assert!(
            t.bytes()
                .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
        );
        assert_ne!(t, random_text(24));
    }
}
