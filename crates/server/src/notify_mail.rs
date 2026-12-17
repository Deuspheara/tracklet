//! Notifications by email (`EmailPrefs`), looked at every minute. What a person has not read in
//! the app by then goes out: soon in the immediate mode, gathered and later in the digest mode,
//! sooner when something is urgent. Each notification is considered once: a cursor per person
//! says how far.
//! Owns: `run`, `run_all`, `due`. Entry points: the server's minute job (and tests, with their own clock).
//! Not allowed: changing synced rows.
use crate::clock::now_ms;
use crate::mail;
use crate::mail_html::Entry;
use crate::state::AppState;
use model::*;
use sync_server::{AuthCtx, Scopes, Store, StoreTx};
use uuid::Uuid;

const MINUTE_MS: i64 = 60_000;
/// Time to read something in the app before it is mailed, unless the server is set to wait longer
/// (`MAIL_IMMEDIATE_DELAY_SECS`).
pub const SOON: i64 = MINUTE_MS;
/// How long a digest waits for what is urgent, and for the rest.
const DIGEST_URGENT: i64 = 15 * MINUTE_MS;
const DIGEST_USUAL: i64 = 120 * MINUTE_MS;
/// Updates listed in one mail.
const LISTED: usize = 20;

/// One unread notification waiting to be mailed, or pushed.
#[derive(Clone, Debug)]
pub struct Pending {
    pub created_at: i64,
    /// Mentions, assignments, reminders and anything about an urgent issue.
    pub urgent: bool,
    pub notification: Uuid,
    pub issue: Uuid,
    /// The issue's, such as `ENG-12`.
    pub identifier: String,
    pub kind: i64,
    pub entry: Entry,
}

impl Pending {
    /// Whether `kinds`, one bit for each, asks for this one.
    pub fn wanted(&self, kinds: i64) -> bool {
        asked(kinds, self.kind)
    }
}

fn asked(kinds: i64, kind: i64) -> bool {
    (0..63).contains(&kind) && kinds & (1 << kind) != 0
}

/// Whether what is `pending` should go out at `now`: as soon as any of it has waited its time.
pub fn due(digest: bool, waiting: impl Iterator<Item = (i64, bool)>, now: i64, soon: i64) -> bool {
    waiting.into_iter().any(|(created_at, urgent)| {
        let wait = match (digest, urgent) {
            (false, _) => soon,
            (true, true) => DIGEST_URGENT,
            (true, false) => DIGEST_USUAL,
        };
        now.saturating_sub(created_at) >= wait
    })
}

fn wording(kind: i64, actor: &str) -> String {
    match kind {
        0 => format!("{actor} assigned you"),
        1 => format!("{actor} mentioned you"),
        2 => format!("{actor} changed the status"),
        3 => format!("{actor} commented"),
        NOTIFICATION_REMINDER => "You asked to be reminded".into(),
        NOTIFICATION_REACTION => format!("{actor} reacted"),
        _ => format!("{actor} completed it"),
    }
}

async fn cursor(st: &AppState, ws: Uuid, user: Uuid) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar("SELECT upto FROM email_cursors WHERE workspace_id = $1 AND user_id = $2")
        .bind(ws)
        .bind(user)
        .fetch_optional(&st.pg)
        .await
}

async fn set_cursor(st: &AppState, ws: Uuid, user: Uuid, upto: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO email_cursors (workspace_id, user_id, upto) VALUES ($1, $2, $3)
         ON CONFLICT (workspace_id, user_id) DO UPDATE SET upto = EXCLUDED.upto",
    )
    .bind(ws)
    .bind(user)
    .bind(upto)
    .execute(&st.pg)
    .await?;
    Ok(())
}

fn unread(n: &Row) -> bool {
    n.get("read_at") == Some(&Value::Null)
}

/// Whether anything unread was made after `after` and by `until`: all a push or a chat message
/// needs to know before it reads the whole inbox with `pending`.
pub(crate) async fn has_new(
    st: &AppState,
    ws: Uuid,
    user: Uuid,
    after: i64,
    until: i64,
) -> anyhow::Result<bool> {
    let mut tx = st.store.begin(ws).await?;
    let notes = tx.find(ModelKind::Notification, "user_id", user).await?;
    Ok(notes.iter().any(|n| {
        let at = n.int("created_at");
        at > after && at <= until && unread(n)
    }))
}

/// Read what `pending` looks at in two round trips instead of five per notification.
async fn prefetch(tx: &mut dyn StoreTx, notes: &[Row]) -> anyhow::Result<()> {
    let mut keys = vec![];
    for n in notes {
        keys.push((ModelKind::NotificationState, notification_state_id(n.id)));
        if let Some(issue) = n.id_field("issue_id") {
            keys.push((ModelKind::Issue, issue));
            keys.push((ModelKind::IssueTrash, issue_trash_id(issue)));
        }
        if let Some(actor) = n.id_field("actor_id") {
            keys.push((ModelKind::User, actor));
        }
    }
    let found = tx.get_many(&keys).await?;
    let teams: Vec<(ModelKind, Uuid)> = found
        .iter()
        .filter(|r| r.model == ModelKind::Issue)
        .filter_map(|r| Some((ModelKind::Team, r.id_field("team_id")?)))
        .collect();
    tx.get_many(&teams).await?;
    Ok(())
}

/// The unread notifications of `user` newer than `since` that their `kinds` ask for.
pub(crate) async fn pending(
    st: &AppState,
    ws: Uuid,
    user: Uuid,
    kinds: i64,
    since: i64,
) -> anyhow::Result<Vec<Pending>> {
    let mut tx = st.store.begin(ws).await?;
    let mut notes = tx.find(ModelKind::Notification, "user_id", user).await?;
    notes.retain(|n| asked(kinds, n.int("kind")) && n.int("created_at") > since && unread(n));
    drop(tx);
    // Most passes have nothing to tell: ask no more of the database then.
    if notes.is_empty() {
        return Ok(vec![]);
    }
    let reader = AuthCtx {
        user_id: user,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    };
    // What they may read now, not when the notification was made.
    let may_read = st.engine.principal(&reader).await?.groups;
    let mut tx = st.store.begin(ws).await?;
    prefetch(tx.as_mut(), &notes).await?;
    let mut out = vec![];
    for n in notes {
        let (kind, created_at) = (n.int("kind"), n.int("created_at"));
        let state = tx
            .get(ModelKind::NotificationState, notification_state_id(n.id))
            .await?;
        if state.as_ref().is_some_and(|s| {
            s.get("archived_at").is_some_and(|v| !v.is_null())
                // Put off until later.
                || s.get("snoozed_until")
                    .and_then(Value::as_int)
                    .is_some_and(|until| until > now_ms())
        }) {
            continue;
        }
        // About an issue still there that they can still read.
        let Some(issue_id) = n.id_field("issue_id") else {
            continue;
        };
        let Some(issue) = tx.get(ModelKind::Issue, issue_id).await? else {
            continue;
        };
        let trashed = tx
            .get(ModelKind::IssueTrash, issue_trash_id(issue_id))
            .await?;
        let readable = issue.groups.iter().any(|g| may_read.contains(g));
        let Some(team) = issue.id_field("team_id").filter(|_| readable) else {
            continue;
        };
        if trashed.is_some() {
            continue;
        }
        let key = match tx.get(ModelKind::Team, team).await? {
            Some(t) => t.str("key").to_string(),
            None => continue,
        };
        let identifier = format!("{key}-{}", issue.int("number"));
        let actor = match n.id_field("actor_id") {
            Some(a) => tx.get(ModelKind::User, a).await?,
            None => None,
        };
        let actor = actor.map_or("Someone".to_string(), |u| u.str("name").to_string());
        out.push(Pending {
            created_at,
            urgent: matches!(kind, 0 | 1 | NOTIFICATION_REMINDER) || issue.int("priority") == 1,
            notification: n.id,
            issue: issue_id,
            identifier: identifier.clone(),
            kind,
            entry: Entry {
                title: format!("{identifier} {}", issue.str("title")),
                detail: wording(kind, &actor),
                url: format!("{}/open#{identifier}", st.cfg.public_url),
            },
        });
    }
    out.sort_by_key(|p| p.created_at);
    Ok(out)
}

/// Whether `ws`, a free one, has sent its notification mails of this month (UTC), when a limit
/// is set. A workspace somebody pays for has none.
async fn over_limit(st: &AppState, ws: Uuid) -> sqlx::Result<bool> {
    let limit = st.cfg.notification_mail_limit;
    if limit <= 0 || crate::billing::workspace_pays(st, ws).await? {
        return Ok(false);
    }
    let sent: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(sent), 0)::bigint FROM mail_counts WHERE workspace_id = $1 \
         AND kind = 'notification' AND day >= date_trunc('month', now() AT TIME ZONE 'utc')::date",
    )
    .bind(ws)
    .fetch_one(&st.pg)
    .await?;
    Ok(sent >= limit)
}

/// Days without signing in after which nobody is mailed any more: it keeps the sender's name
/// clean, and a person who left reads nothing anyway.
const INACTIVE_DAYS: i32 = 30;

/// Whether the account behind `address` has not signed in or used the app for a month. An address
/// with no account is not told apart: it is mailed as before.
async fn inactive(st: &AppState, address: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE email = $1 AND kind = 0)
            AND NOT EXISTS(
              SELECT 1 FROM api_tokens t JOIN accounts a ON a.id = t.account_id
              WHERE a.email = $1 AND t.kind <> 'agent'
                AND coalesce(t.last_used_at, t.created_at) > now() - make_interval(days => $2))",
    )
    .bind(address.to_lowercase())
    .bind(INACTIVE_DAYS)
    .fetch_one(&st.pg)
    .await
}

/// What one person is due in one workspace: to be mailed, with the others they have elsewhere.
struct Due {
    ws: Uuid,
    user: Uuid,
    address: String,
    /// Where the cursor goes once it is mailed.
    upto: i64,
    waiting: Vec<Pending>,
}

/// What is due in `ws` at `now` (ms), person by person; notes where things stand for those who
/// have just switched on, and sets aside what is over the limit of the month.
async fn due_in(st: &AppState, ws: Uuid, now: i64) -> anyhow::Result<Vec<Due>> {
    let mut tx = st.store.begin(ws).await?;
    let people = tx.find(ModelKind::EmailPrefs, "queue_id", ws).await?;
    let mut recipients = vec![];
    for p in &people {
        let Some(user) = p.id_field("user_id") else {
            continue;
        };
        if let Some(u) = tx.get(ModelKind::User, user).await?
            && u.int("kind") != USER_AGENT
            // Removed people keep their preferences, and get nothing.
            && tx
                .find(ModelKind::Membership, "user_id", user)
                .await?
                .iter()
                .any(|m| m.id_field("team_id").is_none())
        {
            recipients.push((p.clone(), user, u.str("email").to_string()));
        }
    }
    drop(tx);
    let mut due_now = vec![];
    for (prefs, user, address) in recipients {
        let enabled = prefs.get("enabled") == Some(&Value::Bool(true));
        let since = match cursor(st, ws, user).await? {
            Some(c) if enabled => c,
            // Switched off, or on for the first time: nothing from before is ever mailed.
            _ => {
                set_cursor(st, ws, user, now).await?;
                continue;
            }
        };
        // An address that bounced or complained is not written to again.
        if crate::mail_suppress::is_suppressed(&st.pg, &address).await? {
            continue;
        }
        // Nothing for someone away. The cursor stays: on their return, what is still unread is
        // mailed once, and what they read meanwhile never is.
        if inactive(st, &address).await? {
            continue;
        }
        let waiting = pending(st, ws, user, prefs.int("kinds"), since).await?;
        let digest = prefs.get("digest") == Some(&Value::Bool(true));
        if !due(
            digest,
            waiting.iter().map(|p| (p.created_at, p.urgent)),
            now,
            st.cfg.notification_mail_delay_ms,
        ) {
            continue;
        }
        let upto = waiting.last().map_or(since, |p| p.created_at);
        // Past the limit of the month: what is waiting stays in the app, and is not mailed later.
        if over_limit(st, ws).await? {
            set_cursor(st, ws, user, upto).await?;
            tracing::info!(%ws, "notification mail limit of the month reached");
            continue;
        }
        due_now.push(Due {
            ws,
            user,
            address,
            upto,
            waiting,
        });
    }
    Ok(due_now)
}

async fn workspace_name(st: &AppState, ws: Uuid) -> sqlx::Result<String> {
    let name = sqlx::query_scalar("SELECT name FROM workspaces_index WHERE workspace_id = $1")
        .bind(ws)
        .fetch_optional(&st.pg)
        .await?;
    Ok(name.unwrap_or_default())
}

/// One mail for each address, whatever the number of workspaces it is due in. Returns how many
/// mails went out.
async fn deliver(st: &AppState, due_now: Vec<Due>) -> anyhow::Result<usize> {
    let mut by_address: std::collections::BTreeMap<String, Vec<Due>> = Default::default();
    for d in due_now {
        by_address
            .entry(d.address.to_lowercase())
            .or_default()
            .push(d);
    }
    let mut sent = 0;
    for (_, group) in by_address {
        let mut all: Vec<(Uuid, &Pending)> = group
            .iter()
            .flat_map(|d| d.waiting.iter().map(|p| (d.ws, p)))
            .collect();
        all.sort_by_key(|(_, p)| p.created_at);
        // Where two workspaces write to one person, say which is which.
        let several = group.iter().skip(1).any(|d| d.ws != group[0].ws);
        let mut names = std::collections::HashMap::new();
        if several {
            for d in &group {
                names.insert(d.ws, workspace_name(st, d.ws).await?);
            }
        }
        let entries: Vec<Entry> = all
            .iter()
            .take(LISTED)
            .map(|(ws, p)| {
                let mut entry = p.entry.clone();
                if let Some(name) = names.get(ws).filter(|n| !n.is_empty()) {
                    entry.detail = format!("{name}: {}", entry.detail);
                }
                entry
            })
            .collect();
        let more = all.len() - entries.len();
        let message = mail::notification_message(&st.cfg.public_url, &entries, more);
        // About one issue: a reply comments on it (issues from email, when set up).
        let reply_to = match all.as_slice() {
            [(ws, one)] => {
                let user = group
                    .iter()
                    .find(|d| d.ws == *ws)
                    .map_or(Uuid::nil(), |d| d.user);
                crate::inbound::reply_address(st, *ws, one.issue, user).await?
            }
            _ => None,
        };
        let address = &group[0].address;
        match st
            .mailer
            .send_replying(address, message, reply_to.as_deref())
            .await
        {
            Ok(()) => {
                for d in &group {
                    set_cursor(st, d.ws, d.user, d.upto).await?;
                }
                // Counted once, under the workspace with most to say.
                let busiest = group.iter().max_by_key(|d| d.waiting.len()).map(|d| d.ws);
                crate::mail_count::record(&st.pg, busiest, crate::mail_count::Kind::Notification)
                    .await;
                sent += 1;
            }
            // Kept for the next run.
            // Named by account: the log holds no address.
            Err(e) => {
                let account = group[0].user;
                tracing::warn!(error = %e, %account, "notification mail not sent")
            }
        }
    }
    Ok(sent)
}

/// Send what is due in `ws` at `now` (ms); returns how many mails went out.
pub async fn run(st: &AppState, ws: Uuid, now: i64) -> anyhow::Result<usize> {
    deliver(st, due_in(st, ws, now).await?).await
}

/// Send what is due in every workspace at `now` (ms): a person in several gets one mail. Returns
/// how many mails went out.
pub async fn run_all(st: &AppState, now: i64) -> anyhow::Result<usize> {
    let mut due_now = vec![];
    for ws in st.store.list_workspaces().await.unwrap_or_default() {
        match due_in(st, ws, now).await {
            Ok(found) => due_now.extend(found),
            Err(e) => tracing::warn!(?e, %ws, "notification mails failed"),
        }
    }
    deliver(st, due_now).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urgent_things_wait_less_in_a_digest() {
        let at = |digest, urgent, age| due(digest, [(0, urgent)].into_iter(), age, SOON);
        assert!(!at(false, false, SOON - 1) && at(false, false, SOON));
        assert!(!at(true, true, DIGEST_URGENT - 1) && at(true, true, DIGEST_URGENT));
        assert!(!at(true, false, DIGEST_URGENT) && at(true, false, DIGEST_USUAL));
        assert!(!due(true, std::iter::empty(), i64::MAX, SOON));
        // A server set to wait five minutes holds the immediate mode back as long.
        let five = 5 * MINUTE_MS;
        assert!(!due(false, [(0, false)].into_iter(), five - 1, five));
        assert!(due(false, [(0, false)].into_iter(), five, five));
    }
}
