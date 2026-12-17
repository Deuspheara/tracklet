//! Deleting a workspace and everything in it (TRK-195): when its only member deletes their
//! account and ticks it (`web::account`), or by the operator (`--erase-workspace`).
//!
//! In this order, each step safe to run again, so that an attempt stopped part way is finished by
//! the next one:
//! 1. The door closes: the workspace is marked deleting (`workspaces_index.deleting_at`) and listed
//!    nowhere, its memberships are deleted through the engine (so it opens nowhere, on any
//!    replica: nobody is a member), and the live connections of its members are closed.
//! 2. What reaches outside lets go: each connection is released (the provider told and its tokens
//!    revoked there, best effort: a provider that cannot be reached is logged and passed, never
//!    blocking) and its sync stopped, then deleted with its tokens; the outgoing webhooks are
//!    deleted.
//! 3. Its files go from object storage: everything under `attachments/<ws>/` and `snapshots/<ws>/`.
//! 4. Its rows go, table by table, `BATCH` at a time.
//! 5. Last, in one transaction: its own agents' accounts, the memberships and the
//!    `workspaces_index` row. Without that row the deletion is done and the slug is free again.
//!
//! Backups keep it until they are pruned. The provider side of a GitHub App or Slack installation
//! stays installed when the provider could not be told.
//! Owns: `plan`, `erase`, `TABLES`. Depends on: the engine (memberships), `integrations`,
//! `snapshots::Blobs`.
use crate::state::AppState;
use futures::{StreamExt, TryStreamExt};
use model::*;
use object_store::{ObjectStore, path::Path as OPath};
use protocol::{Op, ServerMsg};
use sync_server::{testkit::system_ctx, transaction};
use uuid::Uuid;

/// Rows deleted by one statement: the change log never holds one huge transaction.
const BATCH: i64 = 10_000;

/// Every table naming a workspace in `workspace_id`, in the order their rows go, but for
/// `workspace_members` and `workspaces_index`, which go last. A new such table must be added here:
/// a test reads the schema.
pub const TABLES: [&str; 47] = [
    // Sync data.
    "sync_actions",
    "entity_refs",
    "entities",
    "deleted_rows",
    "snapshots",
    "applied_txs",
    "counters",
    "workspace_sync_state",
    "push_cursors",
    "email_cursors",
    "mail_counts",
    // Planning and settings.
    "invitations",
    "team_resources",
    "pinned_git_links",
    "import_runs",
    "link_previews",
    "inbound_addresses",
    "inbound_reply_tokens",
    "inbound_mails",
    "content_reports",
    "billing_seats",
    "billing_teams",
    "chat_prefs",
    "push_prefs",
    // Integrations (connections take their streams, events, tokens, effects and dead letters).
    "chat_identities",
    "sentry_issue_links",
    "connect_states",
    "connections",
    "github_deliveries",
    "github_team_rules",
    "github_integrations",
    "webhooks",
    "change_origins",
    "change_authors",
    "outside_rows",
    "row_authors",
    "agent_creators",
    // AI (runs take their messages).
    "ai_writes",
    "ai_approvals",
    "ai_grants",
    "ai_tool_calls",
    "ai_runs",
    "storage_files",
    "ai_settings",
    "ai_gate_locks",
    // Access kept to this workspace (grants take their codes and refresh tokens).
    "oauth_grants",
    "api_tokens",
];

/// How far a deletion goes: all of it, or (for tests of an attempt stopped part way) through
/// one step.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Step {
    Door,
    Outside,
    Files,
    Rows,
    Done,
}

/// What deleting a workspace would take.
pub struct Plan {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    /// People who are members (agents do not count).
    pub people: i64,
    /// Its own agents: members of it and of no other workspace, deleted with it.
    pub agents: i64,
    pub connections: i64,
    /// Files in object storage; `None` without object storage.
    pub files: Option<usize>,
    /// Rows per table, those with any.
    pub rows: Vec<(&'static str, i64)>,
    /// A deletion was started and stopped part way.
    pub deleting: bool,
}

impl Plan {
    /// The report of the operator's command.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!(
            "{} ({}): {} people, {} agents of its own, {} connections, {} files",
            self.slug,
            self.name,
            self.people,
            self.agents,
            self.connections,
            self.files
                .map_or("no object storage, so no".into(), |n| n.to_string()),
        )];
        if self.deleting {
            out.push("A deletion of it was started and did not finish.".into());
        }
        out.extend(self.rows.iter().map(|(t, n)| format!("  {t}: {n} rows")));
        out
    }
}

/// The workspace called `slug`.
pub async fn find(st: &AppState, slug: &str) -> anyhow::Result<Uuid> {
    sqlx::query_scalar!(
        "SELECT workspace_id FROM workspaces_index WHERE slug = $1",
        slug
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| anyhow::anyhow!("no workspace {slug}"))
}

/// What deleting `ws` would take. Changes nothing.
pub async fn plan(st: &AppState, ws: Uuid) -> anyhow::Result<Plan> {
    let found = sqlx::query!(
        r#"SELECT slug, name, deleting_at IS NOT NULL AS "deleting!",
             (SELECT count(*) FROM workspace_members m JOIN accounts a ON a.id = m.account_id
              WHERE m.workspace_id = $1 AND a.kind = 0) AS "people!",
             (SELECT count(*) FROM connections WHERE workspace_id = $1) AS "connections!"
           FROM workspaces_index WHERE workspace_id = $1"#,
        ws
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| anyhow::anyhow!("no such workspace"))?;
    let mut rows = Vec::new();
    for table in TABLES {
        let sql = format!("SELECT count(*) FROM {table} WHERE workspace_id = $1");
        // The table name is one of `TABLES`; the workspace is bound.
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(ws)
            .fetch_one(&st.pg)
            .await?;
        if n > 0 {
            rows.push((table, n));
        }
    }
    let files = match &st.blobs {
        Some(blobs) => {
            let mut n = 0;
            for prefix in prefixes(ws) {
                let found: Vec<_> = blobs.s3.list(Some(&prefix)).try_collect().await?;
                n += found.len();
            }
            Some(n)
        }
        None => None,
    };
    Ok(Plan {
        id: ws,
        slug: found.slug,
        name: found.name,
        people: found.people,
        agents: own_agents(&st.pg, ws).await?.len() as i64,
        connections: found.connections,
        files,
        rows,
        deleting: found.deleting,
    })
}

/// Delete `ws` and everything in it. Safe to run again after a failure part way; a workspace
/// already gone is done.
pub async fn erase(st: &AppState, ws: Uuid) -> anyhow::Result<()> {
    erase_through(st, ws, Step::Done).await
}

/// [`erase`], stopping after `last`: an attempt that failed there, for tests.
#[doc(hidden)]
pub async fn erase_through(st: &AppState, ws: Uuid, last: Step) -> anyhow::Result<()> {
    // One deletion of a workspace at a time, on every replica, held until it ends, failed or not.
    let key = format!("erase-workspace:{ws}");
    let Some(lock) = crate::erase::Exclusive::take(&st.pg, &key).await? else {
        anyhow::bail!("this workspace is already being deleted");
    };
    let done = erase_locked(st, ws, last).await;
    lock.release().await;
    done
}

async fn erase_locked(st: &AppState, ws: Uuid, last: Step) -> anyhow::Result<()> {
    let exists = sqlx::query_scalar!(
        "SELECT workspace_id FROM workspaces_index WHERE workspace_id = $1",
        ws
    )
    .fetch_optional(&st.pg)
    .await?;
    if exists.is_none() {
        return Ok(());
    }
    close(st, ws).await?;
    if last >= Step::Outside {
        let_go(st, ws).await?;
    }
    if last >= Step::Files {
        delete_files(st, ws).await?;
    }
    if last >= Step::Rows {
        delete_rows(st, ws).await?;
    }
    if last >= Step::Done {
        finish(st, ws).await?;
        tracing::info!(%ws, "a workspace was deleted");
    }
    Ok(())
}

/// Step 1: listed and opened nowhere, and nobody connected to it any more.
async fn close(st: &AppState, ws: Uuid) -> anyhow::Result<()> {
    sqlx::query!(
        "UPDATE workspaces_index SET deleting_at = coalesce(deleting_at, now()) WHERE workspace_id = $1",
        ws
    )
    .execute(&st.pg)
    .await?;
    // Its seats are charged no more.
    crate::billing_stripe::team::close(st, ws).await?;
    // Named first: a workspace's keys are deleted with the membership they rest on.
    let tokens: Vec<Uuid> = sqlx::query_scalar!(
        r#"SELECT t.id AS "id!" FROM api_tokens t JOIN workspace_members m ON m.account_id = t.account_id
           WHERE m.workspace_id = $1
           UNION SELECT id FROM api_tokens WHERE workspace_id = $1"#,
        ws
    )
    .fetch_all(&st.pg)
    .await?;
    // Through the engine, so that every replica and every socket learns that nobody is a member.
    let memberships: Vec<Uuid> = sqlx::query_scalar!(
        "SELECT id FROM entities WHERE workspace_id = $1 AND model = $2",
        ws,
        ModelKind::Membership.name()
    )
    .fetch_all(&st.pg)
    .await?;
    let ops: Vec<Op> = memberships
        .into_iter()
        .map(|id| Op::Delete {
            model: ModelKind::Membership,
            id,
        })
        .collect();
    for batch in ops.chunks(150) {
        match st
            .engine
            .mutate(&system_ctx(ws, Uuid::nil()), transaction(batch.to_vec()))
            .await?
        {
            ServerMsg::Ack { .. } => {}
            other => anyhow::bail!("the memberships could not be deleted: {other:?}"),
        }
    }
    for token in tokens {
        st.hub.publish_revoked(ws, token).await;
    }
    st.web.forget(ws);
    Ok(())
}

/// Step 2: connections released and stopped, webhooks gone.
async fn let_go(st: &AppState, ws: Uuid) -> anyhow::Result<()> {
    let connections = sqlx::query_scalar!("SELECT id FROM connections WHERE workspace_id = $1", ws)
        .fetch_all(&st.pg)
        .await?;
    for connection in connections {
        // A provider that cannot be reached, or a token it already revoked, never keeps the
        // workspace: `release` tells the provider best effort, and anything else that goes wrong
        // here is logged and passed. Its tokens go with the connection's row just below.
        let why = "the workspace was deleted";
        if let Err(e) = crate::integrations::release(st, connection, why).await {
            tracing::warn!(%ws, %connection, error = %e, "a connection could not be released");
        }
        // Its workflow is told to stop, and finds the connection gone if it wakes first.
        let mut tx = st.pg.begin().await?;
        crate::integrations::outbox::enqueue_sync(
            &mut tx,
            connection,
            crate::integrations::contract::sync::STOP,
        )
        .await?;
        sqlx::query!("DELETE FROM connections WHERE id = $1", connection)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    sqlx::query!("DELETE FROM webhooks WHERE workspace_id = $1", ws)
        .execute(&st.pg)
        .await?;
    Ok(())
}

fn prefixes(ws: Uuid) -> [OPath; 2] {
    [
        OPath::from(format!("attachments/{ws}")),
        OPath::from(format!("snapshots/{ws}")),
    ]
}

/// Step 3: every object under the workspace's prefixes. One already gone is fine.
async fn delete_files(st: &AppState, ws: Uuid) -> anyhow::Result<()> {
    let Some(blobs) = &st.blobs else {
        return Ok(());
    };
    for prefix in prefixes(ws) {
        let found = blobs.s3.list(Some(&prefix)).map_ok(|o| o.location).boxed();
        let mut deleted = blobs.s3.delete_stream(found);
        while let Some(done) = deleted.next().await {
            match done {
                Ok(_) | Err(object_store::Error::NotFound { .. }) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(())
}

/// Step 4: the rows of every table, `BATCH` at a time.
async fn delete_rows(st: &AppState, ws: Uuid) -> anyhow::Result<()> {
    for table in TABLES {
        // The log is partitioned by workspace: its key picks the rows.
        let sql = if table == "sync_actions" {
            "DELETE FROM sync_actions WHERE workspace_id = $1 AND sync_id IN
               (SELECT sync_id FROM sync_actions WHERE workspace_id = $1 ORDER BY sync_id LIMIT $2)"
                .to_string()
        } else {
            format!(
                "DELETE FROM {table} WHERE ctid = ANY(ARRAY(
                   SELECT ctid FROM {table} WHERE workspace_id = $1 LIMIT $2))"
            )
        };
        loop {
            // The table name is one of `TABLES`; the workspace is bound.
            let done = sqlx::query(sqlx::AssertSqlSafe(sql.clone()))
                .bind(ws)
                .bind(BATCH)
                .execute(&st.pg)
                .await?;
            if (done.rows_affected() as i64) < BATCH {
                break;
            }
        }
    }
    Ok(())
}

/// The agents that are members of `ws` and of no other workspace.
async fn own_agents(pg: &sqlx::PgPool, ws: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT a.id FROM accounts a JOIN workspace_members m ON m.account_id = a.id
         WHERE m.workspace_id = $1 AND a.kind = 1
           AND NOT EXISTS (SELECT 1 FROM workspace_members o
                           WHERE o.account_id = a.id AND o.workspace_id <> $1)",
        ws
    )
    .fetch_all(pg)
    .await
}

/// Step 5: its own agents, the memberships and the workspace itself, at once.
async fn finish(st: &AppState, ws: Uuid) -> anyhow::Result<()> {
    let agents = own_agents(&st.pg, ws).await?;
    let mut tx = st.pg.begin().await?;
    // Their keys, phones and grants go with them.
    sqlx::query!(
        "DELETE FROM accounts WHERE id = ANY($1) AND kind = 1",
        &agents
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!("DELETE FROM workspace_members WHERE workspace_id = $1", ws)
        .execute(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM workspaces_index WHERE workspace_id = $1", ws)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    st.web.forget(ws);
    Ok(())
}
