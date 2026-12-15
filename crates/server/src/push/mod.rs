//! Push notifications to the phone apps: what is new in a person's inbox, sent to each device
//! they are signed in on, within seconds. Each device is told of each notification once, by a
//! cursor of its own: a failure is tried again, a dead token is forgotten, and what was read,
//! put away or snoozed meanwhile is not sent.
//! Owns: `run`, `Sender`, `Senders`. Entry points: the server's push job (and tests, with their
//! own sender and clock). Not allowed: changing synced rows; writing a token or a title to a log.
mod apns;
#[cfg(test)]
mod fake;
mod fcm;
mod jwt;

pub use apns::{Apns, ApnsConfig};
pub use fcm::{Fcm, FcmConfig};

use crate::notify_mail::{self, Pending};
use crate::state::AppState;
use async_trait::async_trait;
use std::sync::Arc;
use uuid::Uuid;

/// Every kind of notification: what is pushed until a person chooses otherwise.
pub const ALL_KINDS: i64 = i64::MAX;
/// Time to read something on screen before a phone is told of it.
const SETTLE: i64 = 5_000;
/// What is older than this is no longer news, however long the sender was away.
const STALE: i64 = 24 * 60 * 60_000;
/// The most pushed to one device in one run: a flood says nothing more than its newest.
const AT_ONCE: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Ios,
    Android,
}

impl Platform {
    pub fn word(self) -> &'static str {
        match self {
            Platform::Ios => "ios",
            Platform::Android => "android",
        }
    }

    pub fn from_word(word: &str) -> Option<Platform> {
        match word {
            "ios" => Some(Platform::Ios),
            "android" => Some(Platform::Android),
            _ => None,
        }
    }
}

/// Where one push goes.
#[derive(Clone, Debug)]
pub struct Device {
    pub platform: Platform,
    pub token: String,
    pub sandbox: bool,
}

/// What one push says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The notification: a push sent again replaces itself rather than showing twice.
    pub id: Uuid,
    /// "ENG-12 Fix the thing".
    pub title: String,
    /// "Grace mentioned you".
    pub body: String,
    /// The address that opens it, in the app or the browser.
    pub url: String,
    /// What groups the pushes of one issue.
    pub thread: String,
    /// How many notifications of that workspace are unread.
    pub badge: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Delivered,
    /// The token reaches no app any more.
    Gone,
    /// Not now; the reason names no token and no text of the message.
    Retry(String),
}

#[async_trait]
pub trait Sender: Send + Sync {
    /// Whether this server can reach phones of `platform` at all.
    fn serves(&self, platform: Platform) -> bool;

    async fn send(&self, device: &Device, message: &Message) -> Outcome;
}

/// The services this server was given keys for.
#[derive(Default)]
pub struct Senders {
    pub apns: Option<Arc<Apns>>,
    pub fcm: Option<Arc<Fcm>>,
}

#[async_trait]
impl Sender for Senders {
    fn serves(&self, platform: Platform) -> bool {
        match platform {
            Platform::Ios => self.apns.is_some(),
            Platform::Android => self.fcm.is_some(),
        }
    }

    async fn send(&self, device: &Device, message: &Message) -> Outcome {
        match device.platform {
            Platform::Ios => match &self.apns {
                Some(apns) => apns.send(device, message).await,
                None => Outcome::Retry("no Apple key".into()),
            },
            Platform::Android => match &self.fcm {
                Some(fcm) => fcm.send(device, message).await,
                None => Outcome::Retry("no Firebase account".into()),
            },
        }
    }
}

impl Senders {
    /// As the settings say; none of either is a server that pushes nothing.
    pub fn from_config(cfg: &crate::config::Config) -> anyhow::Result<Senders> {
        Ok(Senders {
            apns: cfg.apns.as_ref().map(Apns::new).transpose()?.map(Arc::new),
            fcm: cfg.fcm.as_ref().map(Fcm::new).transpose()?.map(Arc::new),
        })
    }

    pub fn any(&self) -> bool {
        self.apns.is_some() || self.fcm.is_some()
    }
}

/// A registered device of a member of one workspace.
struct Registered {
    session: Uuid,
    user: Uuid,
    device: Device,
    /// How far it has been told, or when it registered.
    since: i64,
}

async fn registered(st: &AppState, ws: Uuid) -> sqlx::Result<Vec<Registered>> {
    let rows: Vec<(Uuid, Uuid, String, String, bool, i64)> = sqlx::query_as(
        "SELECT d.session_id, d.account_id, d.platform, d.token, d.sandbox,
                COALESCE(c.upto, (extract(epoch FROM d.created_at) * 1000)::bigint)
         FROM push_devices d
         JOIN api_tokens t ON t.id = d.session_id
         JOIN workspace_members m ON m.account_id = d.account_id AND m.workspace_id = $1
                                  AND holds_role($1, d.account_id)
         LEFT JOIN push_cursors c ON c.session_id = d.session_id AND c.workspace_id = $1
         WHERE t.expires_at IS NULL OR t.expires_at > now()
         ORDER BY d.account_id, d.session_id",
    )
    .bind(ws)
    .fetch_all(&st.pg)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(session, user, platform, token, sandbox, since)| {
            Some(Registered {
                session,
                user,
                device: Device {
                    platform: Platform::from_word(&platform)?,
                    token,
                    sandbox,
                },
                since,
            })
        })
        .collect())
}

/// The kinds `user` has pushed in `ws`.
pub async fn kinds(st: &AppState, ws: Uuid, user: Uuid) -> sqlx::Result<i64> {
    let chosen: Option<i64> =
        sqlx::query_scalar("SELECT kinds FROM push_prefs WHERE workspace_id = $1 AND user_id = $2")
            .bind(ws)
            .bind(user)
            .fetch_optional(&st.pg)
            .await?;
    Ok(chosen.unwrap_or(ALL_KINDS))
}

async fn told(st: &AppState, session: Uuid, ws: Uuid, upto: i64) -> sqlx::Result<()> {
    // The device may have signed out meanwhile: then there is nothing to remember.
    sqlx::query(
        "INSERT INTO push_cursors (session_id, workspace_id, upto)
         SELECT session_id, $2, $3 FROM push_devices WHERE session_id = $1
         ON CONFLICT (session_id, workspace_id) DO UPDATE SET upto = EXCLUDED.upto",
    )
    .bind(session)
    .bind(ws)
    .bind(upto)
    .execute(&st.pg)
    .await?;
    Ok(())
}

async fn forget(st: &AppState, session: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM push_devices WHERE session_id = $1")
        .bind(session)
        .execute(&st.pg)
        .await?;
    Ok(())
}

/// `slug` names the workspace in the address: two workspaces may both have an `ENG-1`.
fn message(p: &Pending, badge: usize, public_url: &str, slug: Option<&str>) -> Message {
    let url = match slug {
        Some(slug) => format!("{public_url}/app/{slug}/issue/{}", p.identifier),
        None => p.entry.url.clone(),
    };
    Message {
        id: p.notification,
        title: p.entry.title.clone(),
        body: p.entry.detail.clone(),
        url,
        thread: p.identifier.clone(),
        badge,
    }
}

/// Push what is new in `ws` at `now` (ms) through `sender`; returns how many pushes arrived.
pub async fn run(st: &AppState, sender: &dyn Sender, ws: Uuid, now: i64) -> anyhow::Result<usize> {
    let mut delivered = 0;
    let slug: Option<String> =
        sqlx::query_scalar("SELECT slug FROM workspaces_index WHERE workspace_id = $1")
            .bind(ws)
            .fetch_optional(&st.pg)
            .await?;
    for target in registered(st, ws).await? {
        if !sender.serves(target.device.platform) {
            continue;
        }
        let since = target.since.max(now.saturating_sub(STALE));
        if !notify_mail::has_new(st, ws, target.user, since, now - SETTLE).await? {
            continue;
        }
        // All that is unread is counted for the badge; the chosen kinds are what is said.
        let unread = notify_mail::pending(st, ws, target.user, ALL_KINDS, i64::MIN).await?;
        let wanted = kinds(st, ws, target.user).await?;
        let due: Vec<&Pending> = unread
            .iter()
            .filter(|p| p.created_at > since && p.created_at <= now - SETTLE)
            .collect();
        let Some(newest) = due.last().map(|p| p.created_at) else {
            continue;
        };
        let chosen: Vec<&&Pending> = due.iter().filter(|p| p.wanted(wanted)).collect();
        let skipped = chosen.len().saturating_sub(AT_ONCE);
        let mut upto = None;
        let mut failed = false;
        for pending in chosen.into_iter().skip(skipped) {
            let said = message(pending, unread.len(), &st.cfg.public_url, slug.as_deref());
            match sender.send(&target.device, &said).await {
                Outcome::Delivered => {
                    delivered += 1;
                    upto = Some(pending.created_at);
                }
                Outcome::Gone => {
                    forget(st, target.session).await?;
                    failed = true;
                    upto = None;
                    break;
                }
                Outcome::Retry(reason) => {
                    // What went before it stays told; this and what follows is tried again.
                    let platform = target.device.platform.word();
                    tracing::warn!(platform, reason, %ws, "a push was not sent");
                    failed = true;
                    break;
                }
            }
        }
        let reached = if failed { upto } else { Some(newest) };
        if let Some(reached) = reached {
            told(st, target.session, ws, reached).await?;
        }
    }
    metrics::counter!("tracklet_push_sent_total").increment(delivered as u64);
    Ok(delivered)
}
