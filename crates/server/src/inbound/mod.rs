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
//! Owns: `webhook_routes`, `reply_address`, `prune`, and what becomes of a mail.
//! Not allowed: SQL (`store`), answering mail, or writing as anyone but the sender.
mod address;
pub mod parse;
mod sign;
mod store;
mod write;

pub use address::admin_routes;
pub use sign::signature;

use crate::clock::now_secs;
use crate::config::InboundMailConfig;
use crate::{api, error::*, state::*, throttle, throttle::ClientIp};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use parse::Inbound;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Duration;
use uuid::Uuid;

/// The largest raw mail read.
const MAX_MAIL: usize = 10 * 1024 * 1024;
/// Longest wait for the provider to send a mail's bytes.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Mails acted on per sender, and per team, in an hour.
const PER_SENDER: u32 = 20;
const PER_TEAM: u32 = 100;
/// How long a notification mail's reply address works.
const REPLY_DAYS: i32 = 90;
/// How long an outcome is kept.
const KEEP_DAYS: i32 = 30;
/// The local part of a reply address: `reply+<token>`.
const REPLY_PREFIX: &str = "reply+";

pub fn webhook_routes() -> Router<AppState> {
    Router::new().route("/webhooks/inbound-mail", post(receive))
}

fn refuse(status: StatusCode, why: &str) -> Response {
    (status, why.to_string()).into_response()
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
    if let Some(response) = too_large(&headers) {
        return response;
    }
    let Some(mut slot) = st.webhooks.slot(Some(&address)) else {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "busy");
    };
    let raw = match read(body).await {
        Ok(raw) => raw,
        Err(response) => return response,
    };
    if let Err(why) = sign::signed(&cfg, &headers, &raw, now_secs()) {
        let _ =
            crate::integrations::alerts::note(&st.pg, crate::integrations::alerts::BAD_SIGNATURE)
                .await;
        return refuse(StatusCode::UNAUTHORIZED, why);
    }
    slot.proven();
    deliver(&st, &cfg, &headers, &raw).await
}

/// A mail that says it is too large is refused before it is read.
fn too_large(headers: &HeaderMap) -> Option<Response> {
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|l| l.parse::<usize>().ok());
    declared
        .is_some_and(|l| l > MAX_MAIL)
        .then(|| refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large"))
}

/// The raw mail, within its size and time limits.
#[allow(clippy::result_large_err)]
async fn read(body: Body) -> Result<Bytes, Response> {
    match tokio::time::timeout(READ_TIMEOUT, axum::body::to_bytes(body, MAX_MAIL)).await {
        Ok(Ok(b)) => Ok(b),
        Ok(Err(_)) => Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large")),
        Err(_) => Err(refuse(StatusCode::REQUEST_TIMEOUT, "too slow")),
    }
}

/// Act on a signed mail and tell the provider what became of it.
async fn deliver(
    st: &AppState,
    cfg: &InboundMailConfig,
    headers: &HeaderMap,
    raw: &[u8],
) -> Response {
    let recipient = headers
        .get("x-tracklet-recipient")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let outcome = match handle(st, cfg, recipient, raw).await {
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

/// The place a recipient address stands for, if it is one of ours.
async fn target_of(
    st: &AppState,
    cfg: &InboundMailConfig,
    recipient: &str,
) -> ApiResult<Option<Target>> {
    Ok(match destination(cfg, recipient) {
        Some(Destination::Team(local)) => store::team_of(&st.pg, &local)
            .await?
            .map(|(ws, team)| Target::Team { ws, team }),
        Some(Destination::Reply(token)) => {
            let hash = Sha256::digest(token.as_bytes()).to_vec();
            store::reply_of(&st.pg, hash)
                .await?
                .map(|(ws, issue, user)| Target::Reply { ws, issue, user })
        }
        None => None,
    })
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
    let Some(target) = target_of(st, cfg, recipient).await? else {
        return Ok(Outcome::UnknownAddress);
    };
    let team = match &target {
        Target::Team { team, .. } => Some(*team),
        Target::Reply { .. } => None,
    };
    let key = mail_key(&target, &mail, raw);
    if !store::receive_once(&st.pg, &key, target.ws(), team).await? {
        return Ok(Outcome::Duplicate);
    }
    let outcome = match act(st, cfg, &mail, &target).await {
        Ok(o) => o,
        Err(e) => {
            // Let the provider's next attempt run it again.
            store::forget(&st.pg, &key).await?;
            return Err(e);
        }
    };
    store::record(&st.pg, &key, outcome.name()).await?;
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

/// Why a mail is dropped before anything is looked up about its sender.
fn dropped(st: &AppState, cfg: &InboundMailConfig, mail: &Inbound) -> Option<Outcome> {
    if mail.automatic {
        return Some(Outcome::Automatic);
    }
    let sender_domain = mail.from.rsplit_once('@').map_or("", |(_, d)| d);
    if Some(&mail.from) == own_address(st).as_ref() || sender_domain == cfg.domain {
        return Some(Outcome::FromThisServer);
    }
    (!mail.authenticated).then_some(Outcome::NotAuthenticated)
}

/// Whether one more mail is within `limit` an hour for `key`.
async fn within(st: &AppState, key: &str, limit: u32) -> ApiResult<bool> {
    match throttle::allow_per(st, key, limit, 3600).await {
        Ok(_) => Ok(true),
        Err(e) if e.0 == StatusCode::TOO_MANY_REQUESTS => Ok(false),
        Err(_) => Err(ApiError::internal("throttle")),
    }
}

/// The sender's limit, then the team's or issue's.
async fn within_limits(st: &AppState, mail: &Inbound, target: &Target) -> ApiResult<bool> {
    let sender = hex(&Sha256::digest(mail.from.as_bytes()));
    if !within(st, &format!("inbound:sender:{sender}"), PER_SENDER).await? {
        return Ok(false);
    }
    let place = match target {
        Target::Team { team, .. } => *team,
        Target::Reply { issue, .. } => *issue,
    };
    within(st, &format!("inbound:place:{place}"), PER_TEAM).await
}

async fn act(
    st: &AppState,
    cfg: &InboundMailConfig,
    mail: &Inbound,
    target: &Target,
) -> ApiResult<Outcome> {
    if let Some(outcome) = dropped(st, cfg, mail) {
        return Ok(outcome);
    }
    if !within_limits(st, mail, target).await? {
        return Ok(Outcome::RateLimited);
    }
    let ws = target.ws();
    // A person, not an agent, of this workspace, by their verified address.
    let Some(account) = store::member_by_email(&st.pg, ws, &mail.from).await? else {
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
        Target::Team { team, .. } => write::issue(st, &ctx, &v, mail, *team).await,
        Target::Reply { issue, user, .. } => {
            // Only the person the notification went to.
            if *user != account {
                return Ok(Outcome::NotAMember);
            }
            write::comment(st, &ctx, &v, mail, *issue).await
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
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
    let hash = Sha256::digest(token.as_bytes()).to_vec();
    store::add_reply_token(&st.pg, hash, (ws, issue, user), REPLY_DAYS).await?;
    Ok(Some(format!("{REPLY_PREFIX}{token}@{}", cfg.domain)))
}

/// Forget outcomes and reply addresses past their time.
pub async fn prune(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    store::prune(pg, KEEP_DAYS).await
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
