//! Applying what a connection's deliveries said, and reconciling it with the provider: what the
//! sync workflow's two activities do, for any connector with the sync ability. What is read is
//! applied by the connector's applier (`Applier`); GitHub's writes go through the sync engine as
//! the GitHub actor (`github::apply`), so it is safe to run again.
//!
//! Owns: `apply_events`, `reconcile`, `read_again`, `prune`, `SyncError`. Tables: `connections`,
//! `connection_streams`, `connector_events`, `sync_dead_letters`.
//! Not allowed: deciding what a pull request means (`github::plan`) or calling a provider other
//! than through `ConnectorGateway`.
use super::Applier;
use super::contract::{SyncOutcome, sync};
use super::schedule::Facts;
use crate::github::payload::{Event, Forge};
use crate::state::AppState;
use connectors::{ConnectionRef, ConnectorError, Cursor, Provider, Stream, SyncSource};
use std::time::Duration;
use uuid::Uuid;

/// How long an applied delivery refuses its replay, and a dead letter is kept.
const KEPT_DAYS: i32 = 30;
/// Waiting deliveries read at a time.
const EVENTS: i64 = 100;
/// Left between two writes, so that a long read does not crowd out the people using the
/// workspace (about 200 writes a second at most).
const PACE: Duration = Duration::from_millis(5);

/// Why a run did not finish.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// The provider asks for this long a pause.
    #[error("the provider asks to wait {}s", .0.as_secs())]
    Wait(Duration),
    /// Worth trying again.
    #[error("{0}")]
    Failed(String),
}

fn failed(e: impl std::fmt::Display) -> SyncError {
    SyncError::Failed(e.to_string())
}

struct Connection {
    workspace: Uuid,
    provider: String,
    external_id: String,
    /// The account's name at the provider (Sentry's organisation).
    account: String,
    revoked: bool,
    /// It keeps tokens, and the person they belong to is no longer in the workspace.
    orphaned: bool,
}

impl Connection {
    /// How its connector's items are applied; a connector this server no longer knows has none.
    fn applier(&self, st: &AppState) -> Option<Applier> {
        st.integrations.get(&self.provider).map(|e| e.applier)
    }
}

async fn load(st: &AppState, id: Uuid) -> Result<Option<Connection>, SyncError> {
    let found = sqlx::query!(
        r#"SELECT workspace_id, provider, external_id, account, revoked_at IS NOT NULL AS "revoked!",
                  (EXISTS (SELECT 1 FROM connector_tokens t WHERE t.connection_id = c.id)
                   AND NOT EXISTS (SELECT 1 FROM workspace_members m
                                   WHERE m.workspace_id = c.workspace_id
                                     AND m.account_id = c.created_by
                                     AND holds_role(c.workspace_id, c.created_by))) AS "orphaned!"
           FROM connections c WHERE id = $1"#,
        id
    )
    .fetch_optional(&st.pg)
    .await
    .map_err(failed)?;
    Ok(found.map(|c| Connection {
        workspace: c.workspace_id,
        provider: c.provider,
        external_id: c.external_id,
        account: c.account,
        revoked: c.revoked,
        orphaned: c.orphaned,
    }))
}

/// A token belongs to the person who granted it: once they left, it is given back (ADR 0031).
async fn orphaned(st: &AppState, id: Uuid, c: &Connection) -> Result<bool, SyncError> {
    let personal = st
        .integrations
        .get(&c.provider)
        .is_some_and(|e| e.connector.description().personal_grant);
    // An installation's tokens (Slack, Sentry) are not the person's who connected (ADR 0032).
    if !c.orphaned || !personal {
        return Ok(false);
    }
    let why = "the person who connected it left the workspace: connect again";
    super::connect::release(st, id, why).await.map_err(failed)?;
    Ok(true)
}

/// What a run changed, noted on the connection.
#[derive(Default)]
struct Ran {
    /// Something was written.
    changed: bool,
    /// A delivery or a read told of a change.
    news: bool,
    /// A change was found that a delivery should have announced.
    unannounced: bool,
    /// Nothing announces this connection's changes: only reading finds them.
    polled: bool,
}

/// Record a run that finished and say how long until the next reconciliation.
async fn finished(
    st: &AppState,
    id: Uuid,
    ran: &Ran,
    reconciled: bool,
) -> Result<SyncOutcome, SyncError> {
    let row = sqlx::query!(
        r#"UPDATE connections SET
               failures = 0,
               problem = NULL,
               changed_at = CASE WHEN $2 THEN now() ELSE changed_at END,
               unannounced_at = CASE WHEN $3 THEN now() ELSE unannounced_at END,
               synced_at = CASE WHEN $4 THEN now() ELSE synced_at END
           WHERE id = $1
           RETURNING
               (extract(epoch FROM now()) * 1000)::bigint AS "now!",
               (extract(epoch FROM signed_at) * 1000)::bigint AS "signed?",
               (extract(epoch FROM unannounced_at) * 1000)::bigint AS "unannounced?",
               (extract(epoch FROM degraded_at) * 1000)::bigint AS "degraded?",
               (extract(epoch FROM changed_at) * 1000)::bigint AS "changed?""#,
        id,
        ran.changed || ran.news,
        ran.unannounced,
        reconciled
    )
    .fetch_optional(&st.pg)
    .await
    .map_err(failed)?;
    let Some(row) = row else {
        return Ok(SyncOutcome::Gone);
    };
    let facts = Facts {
        now: row.now,
        signed: row.signed,
        unannounced: row.unannounced,
        degraded: row.degraded,
        changed: row.changed,
        polled: ran.polled,
    };
    let random = Uuid::new_v4().as_u128() as u32;
    let wait = facts.jittered(&st.cfg.sync_times, f64::from(random) / f64::from(u32::MAX));
    let millis = wait.as_millis() as u64;
    // After deliveries the next run can only come sooner than it was due.
    sqlx::query!(
        "UPDATE connections SET next_sync_at = CASE
             WHEN $2 OR next_sync_at IS NULL OR next_sync_at < now() THEN now() + make_interval(secs => $3)
             ELSE LEAST(next_sync_at, now() + make_interval(secs => $3)) END
         WHERE id = $1",
        id,
        reconciled,
        wait.as_secs_f64()
    )
    .execute(&st.pg)
    .await
    .map_err(failed)?;
    Ok(SyncOutcome::Done {
        changed: ran.changed,
        next_in_ms: millis,
    })
}

/// Count a run that failed; three in a row make the connection degraded.
async fn note_failure(st: &AppState, id: Uuid, problem: &str) {
    let problem: String = problem.chars().take(300).collect();
    let noted = sqlx::query!(
        "UPDATE connections SET failures = failures + 1, problem = $2,
             degraded_at = CASE WHEN failures >= 2 THEN now() ELSE degraded_at END
         WHERE id = $1",
        id,
        problem
    )
    .execute(&st.pg)
    .await;
    if let Err(e) = noted {
        tracing::warn!(error = %e, connection = %id, "could not note a failed sync");
    }
}

async fn dead_letter(st: &AppState, id: Uuid, what: &str, problem: &str) -> Result<(), SyncError> {
    tracing::warn!(connection = %id, what, problem, "an item could not be applied");
    sqlx::query!(
        "INSERT INTO sync_dead_letters (connection_id, what, problem) VALUES ($1, $2, $3)",
        id,
        what,
        problem
    )
    .execute(&st.pg)
    .await
    .map_err(failed)?;
    Ok(())
}

/// How the payloads of the connection `external_id` of `provider` read: its forge, with the
/// address its links point to. Links are always `https://` on the host of the connection's
/// instance (`GITLAB_URL`, or `GITLAB_TOKEN_URL` for connections made there): issues show no
/// other kind of address.
pub(crate) fn forge(st: &AppState, provider: &str, external_id: &str) -> Forge {
    if provider == Provider::Gitlab.name() {
        let base = st.cfg.gitlab.as_ref().map(|g| g.link_base(external_id));
        return Forge::GitLab(base.unwrap_or_else(|| "https://gitlab.com".into()));
    }
    Forge::GitHub
}

/// Apply one parsed event and say whether anything was written.
async fn apply(st: &AppState, c: &Connection, event: &Event) -> Result<bool, SyncError> {
    let done = crate::github::apply_locked(st, c.workspace, &c.provider, event)
        .await
        .map_err(|e| SyncError::Failed(e.1))?;
    if done.written > 0 {
        tokio::time::sleep(PACE * done.written as u32).await;
    }
    Ok(done.written > 0)
}

/// Apply every waiting delivery, oldest first.
async fn waiting(st: &AppState, id: Uuid, c: &Connection, ran: &mut Ran) -> Result<(), SyncError> {
    loop {
        let rows = sqlx::query!(
            r#"SELECT id, kind, body,
                      received_at < now() - interval '1 day' AS "stale!"
               FROM connector_events
               WHERE connection_id = $1 AND applied_at IS NULL ORDER BY id LIMIT $2"#,
            id,
            EVENTS
        )
        .fetch_all(&st.pg)
        .await
        .map_err(failed)?;
        if rows.is_empty() {
            return Ok(());
        }
        let applier = c.applier(st);
        for row in rows {
            let body = row.body.as_deref().unwrap_or_default();
            match applier {
                Some(Applier::CodeLinks) => {
                    match forge(st, &c.provider, &c.external_id).parse(&row.kind, body) {
                        Ok(event @ (Event::Pull(_) | Event::Push(_))) => {
                            ran.news = true;
                            ran.changed |= apply(st, c, &event).await?;
                        }
                        Ok(Event::Ping | Event::Ignored(_)) => {}
                        Err(problem) => {
                            dead_letter(st, id, &format!("delivery {}", row.id), problem).await?;
                        }
                    }
                }
                Some(Applier::ListOnly) => {}
                Some(Applier::SentryIssues) if row.kind == "issue" => {
                    ran.news = true;
                    match super::sentry::apply(st, id, body).await {
                        Ok(wrote) => ran.changed |= wrote,
                        // Sentry could not be asked: the delivery waits for the next run, for a
                        // day at most, so that one that always fails does not hold the rest.
                        Err(e) if is_transient(&e) && !row.stale => return Err(failed(e)),
                        Err(e) => {
                            dead_letter(st, id, &format!("delivery {}", row.id), &e.to_string())
                                .await?;
                        }
                    }
                }
                Some(Applier::SentryIssues) if row.kind == "event_alert" => {
                    ran.news = true;
                    match super::sentry::alert(st, id, body).await {
                        Ok(wrote) => ran.changed |= wrote,
                        // Sentry or Tracklet could not be asked: the alert waits for the next run.
                        Err(e) if is_transient(&e) && !row.stale => return Err(failed(e)),
                        // Shown to the workspace's admins as it is (TRK-232).
                        Err(e) => match e.downcast_ref::<super::sentry::Skipped>() {
                            Some(s) => dead_letter(st, id, &s.what, &s.problem).await?,
                            None => {
                                let what = format!("alert {}", row.id);
                                dead_letter(st, id, &what, &e.to_string()).await?;
                            }
                        },
                    }
                }
                Some(Applier::SentryIssues) => {}
                None => {
                    let problem = "no connector on this server applies it";
                    dead_letter(st, id, &format!("delivery {}", row.id), problem).await?;
                }
            }
            sqlx::query!(
                "UPDATE connector_events SET applied_at = now(), body = NULL WHERE id = $1",
                row.id
            )
            .execute(&st.pg)
            .await
            .map_err(failed)?;
        }
    }
}

/// Whether a failure is worth trying again (Sentry or the database did not answer).
fn is_transient(e: &anyhow::Error) -> bool {
    match e.downcast_ref::<ConnectorError>() {
        Some(ConnectorError::Unavailable(_) | ConnectorError::RateLimited(_)) => true,
        Some(_) => false,
        None => e.downcast_ref::<sqlx::Error>().is_some(),
    }
}

/// What the sync workflow does when told of deliveries.
pub async fn apply_events(st: &AppState, id: Uuid) -> Result<SyncOutcome, SyncError> {
    let Some(c) = load(st, id).await? else {
        return Ok(SyncOutcome::Gone);
    };
    if c.revoked || orphaned(st, id, &c).await? {
        return Ok(SyncOutcome::Revoked);
    }
    let mut ran = Ran::default();
    match waiting(st, id, &c, &mut ran).await {
        Ok(()) => finished(st, id, &ran, false).await,
        Err(e) => {
            note_failure(st, id, &e.to_string()).await;
            Err(e)
        }
    }
}

/// How a call to the provider failed, for this connection.
enum Stop {
    Revoked,
    Skip,
    Error(SyncError),
}

fn stop(e: ConnectorError) -> Stop {
    match e {
        ConnectorError::Revoked | ConnectorError::Refused(_) => Stop::Revoked,
        ConnectorError::NotFound => Stop::Skip,
        ConnectorError::RateLimited(wait) => Stop::Error(SyncError::Wait(wait)),
        e => Stop::Error(failed(e)),
    }
}

async fn cursor(st: &AppState, id: Uuid, stream: &str) -> Result<Cursor, SyncError> {
    let found = sqlx::query!(
        "SELECT since, tag FROM connection_streams WHERE connection_id = $1 AND stream = $2",
        id,
        stream
    )
    .fetch_optional(&st.pg)
    .await
    .map_err(failed)?;
    Ok(found.map_or_else(Cursor::default, |c| Cursor {
        since: c.since,
        tag: c.tag,
    }))
}

async fn save(st: &AppState, id: Uuid, stream: &str, at: &Cursor) -> Result<(), SyncError> {
    sqlx::query!(
        "INSERT INTO connection_streams (connection_id, stream, since, tag)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (connection_id, stream) DO UPDATE SET since = $3, tag = $4",
        id,
        stream,
        at.since,
        at.tag
    )
    .execute(&st.pg)
    .await
    .map_err(failed)?;
    Ok(())
}

/// Read one stream's changes and apply them.
async fn read(
    st: &AppState,
    source: &dyn SyncSource,
    id: Uuid,
    c: &Connection,
    r: &ConnectionRef,
    stream: &Stream,
    ran: &mut Ran,
) -> Result<(), Stop> {
    let at = cursor(st, id, &stream.0).await.map_err(Stop::Error)?;
    let check = source.check(r, stream, &at).await.map_err(stop)?;
    if !check.changed {
        if check.tag != at.tag {
            let kept = Cursor {
                tag: check.tag,
                ..at
            };
            save(st, id, &stream.0, &kept).await.map_err(Stop::Error)?;
        }
        return Ok(());
    }
    let page = source.changes(r, stream, &at).await.map_err(stop)?;
    let late = st.cfg.sync_times.late_after.as_millis() as i64;
    let items = match c.applier(st) {
        Some(Applier::CodeLinks) => page.items.as_slice(),
        _ => &[],
    };
    let forge = forge(st, &c.provider, &c.external_id);
    for item in items {
        match forge.listed(&stream.0, item) {
            Ok(event) => {
                let Event::Pull(pull) = &event else { continue };
                let old = st.engine.clock.now_ms() - pull.updated_at > late;
                if apply(st, c, &event).await.map_err(Stop::Error)? {
                    ran.changed = true;
                    // Before the first read there were no deliveries to miss.
                    // Without webhooks nothing was announced, so nothing was lost.
                    ran.unannounced |= old && at.since.is_some() && !ran.polled;
                }
            }
            Err(problem) => {
                let what = format!(
                    "{}#{}",
                    stream.0,
                    item["number"]
                        .as_i64()
                        .or(item["iid"].as_i64())
                        .unwrap_or(0)
                );
                dead_letter(st, id, &what, problem)
                    .await
                    .map_err(Stop::Error)?;
            }
        }
    }
    save(st, id, &stream.0, &page.next)
        .await
        .map_err(Stop::Error)
}

async fn compare(st: &AppState, id: Uuid, c: &Connection, ran: &mut Ran) -> Result<(), Stop> {
    let source = st
        .integrations
        .get(&c.provider)
        .and_then(|e| e.connector.sync.clone());
    let Some(source) = source else {
        let why = format!("the server has no settings to read {}", c.provider);
        return Err(Stop::Error(failed(why)));
    };
    // Deliveries first: what they announced must not pass for lost.
    waiting(st, id, c, ran).await.map_err(Stop::Error)?;
    let r = ConnectionRef::new(Provider::new(c.provider.clone()), c.external_id.clone())
        .local(id)
        .account(c.account.clone());
    let streams = source.streams(&r).await.map_err(stop)?;
    // Hooks are kept up to date at each reconciliation: added, or repaired when turned off.
    source.watch(&r, &streams).await.map_err(stop)?;
    ran.polled = source.polled(&r).await;
    for stream in &streams {
        match read(st, source.as_ref(), id, c, &r, stream, ran).await {
            Ok(()) | Err(Stop::Skip) => {}
            Err(other) => return Err(other),
        }
    }
    // Names to show for streams whose id is not one (Slack's channels).
    for (stream, label) in source.labels(&r).await {
        sqlx::query(
            "UPDATE connection_streams SET label = $3 WHERE connection_id = $1 AND stream = $2",
        )
        .bind(id)
        .bind(stream)
        .bind(label)
        .execute(&st.pg)
        .await
        .map_err(|e| Stop::Error(failed(e)))?;
    }
    // Repositories the connection no longer reaches are forgotten.
    let listed: Vec<String> = streams.into_iter().map(|s| s.0).collect();
    sqlx::query!(
        "DELETE FROM connection_streams WHERE connection_id = $1 AND NOT stream = ANY($2)",
        id,
        &listed
    )
    .execute(&st.pg)
    .await
    .map_err(|e| Stop::Error(failed(e)))?;
    Ok(())
}

/// What the sync workflow does when a reconciliation is due.
pub async fn reconcile(st: &AppState, id: Uuid) -> Result<SyncOutcome, SyncError> {
    let Some(c) = load(st, id).await? else {
        return Ok(SyncOutcome::Gone);
    };
    if c.revoked || orphaned(st, id, &c).await? {
        return Ok(SyncOutcome::Revoked);
    }
    let mut ran = Ran::default();
    match compare(st, id, &c, &mut ran).await {
        Ok(()) | Err(Stop::Skip) => finished(st, id, &ran, true).await,
        Err(Stop::Revoked) => {
            // Tokens a provider refuses are given back and erased (ADR 0031); an app's
            // connection (GitHub) keeps none.
            let held = sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM connector_tokens WHERE connection_id = $1) AS "held!""#,
                id
            )
            .fetch_one(&st.pg)
            .await
            .map_err(failed)?;
            if held {
                let why = "the provider refused the connection: connect again";
                super::connect::release(st, id, why).await.map_err(failed)?;
            } else {
                sqlx::query!(
                    "UPDATE connections SET revoked_at = now() WHERE id = $1",
                    id
                )
                .execute(&st.pg)
                .await
                .map_err(failed)?;
            }
            Ok(SyncOutcome::Revoked)
        }
        Err(Stop::Error(e)) => {
            if matches!(e, SyncError::Failed(_)) {
                note_failure(st, id, &e.to_string()).await;
            }
            Err(e)
        }
    }
}

/// Forget how far the workspace's connections of `provider` have read and have them read again:
/// what is open is applied to teams that were not enabled before.
pub async fn read_again(st: &AppState, ws: Uuid, provider: &str) -> sqlx::Result<()> {
    let mut tx = st.pg.begin().await?;
    let connections = sqlx::query_scalar!(
        "SELECT id FROM connections
         WHERE workspace_id = $1 AND provider = $2 AND revoked_at IS NULL",
        ws,
        provider
    )
    .fetch_all(&mut *tx)
    .await?;
    for id in connections {
        sqlx::query!(
            "DELETE FROM connection_streams WHERE connection_id = $1",
            id
        )
        .execute(&mut *tx)
        .await?;
        super::outbox::enqueue_sync(&mut tx, id, sync::SYNC_NOW).await?;
    }
    tx.commit().await
}

/// Forget applied deliveries after the replay window, deliveries a revoked connection never
/// applied, and old dead letters.
pub async fn prune(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM connector_events
         WHERE applied_at < now() - make_interval(days => $1)
            OR (applied_at IS NULL AND received_at < now() - make_interval(days => $1)
                AND connection_id IN (SELECT id FROM connections WHERE revoked_at IS NOT NULL))",
        KEPT_DAYS
    )
    .execute(pg)
    .await?;
    sqlx::query!(
        "DELETE FROM sync_dead_letters WHERE created_at < now() - make_interval(days => $1)",
        KEPT_DAYS
    )
    .execute(pg)
    .await?;
    Ok(())
}
