//! The queries behind GitHub's settings and deliveries.
//!
//! Owns: the SQL of `admin`, `rules` and `webhook` (`github_integrations`, `github_team_rules`,
//! `github_deliveries`). Not allowed: routes, checks or anything about a response.
use super::plan::Rule;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// The ids of the teams of `ws`.
pub(super) async fn team_ids(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM entities WHERE workspace_id = $1 AND model = 'team'",
        ws
    )
    .fetch_all(pg)
    .await
}

/// The stored rule of one team.
pub(super) struct TeamRule {
    pub(super) team_id: Uuid,
    pub(super) enabled: bool,
    pub(super) on_start: Option<Uuid>,
    pub(super) on_review: Option<Uuid>,
    pub(super) on_merge: Option<Uuid>,
}

pub(super) async fn team_rules(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<TeamRule>> {
    sqlx::query_as!(
        TeamRule,
        "SELECT team_id, enabled, on_start, on_review, on_merge FROM github_team_rules
         WHERE workspace_id = $1",
        ws
    )
    .fetch_all(pg)
    .await
}

pub(super) struct StoredRule {
    pub(super) enabled: bool,
    pub(super) on_start: Option<Uuid>,
    pub(super) on_review: Option<Uuid>,
    pub(super) on_merge: Option<Uuid>,
}

pub(super) async fn team_rule(
    pg: &PgPool,
    ws: Uuid,
    team: Uuid,
) -> sqlx::Result<Option<StoredRule>> {
    sqlx::query_as!(
        StoredRule,
        "SELECT enabled, on_start, on_review, on_merge FROM github_team_rules
         WHERE workspace_id = $1 AND team_id = $2",
        ws,
        team
    )
    .fetch_optional(pg)
    .await
}

pub(super) async fn save_rule(
    pg: &PgPool,
    ws: Uuid,
    team: Uuid,
    enabled: bool,
    rule: &Rule,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO github_team_rules
             (workspace_id, team_id, enabled, on_start, on_review, on_merge)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (workspace_id, team_id) DO UPDATE
             SET enabled = $3, on_start = $4, on_review = $5, on_merge = $6",
        ws,
        team,
        enabled,
        rule.on_start,
        rule.on_review,
        rule.on_merge
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// Whether `ws` has the webhook, or a connection of one of `providers`.
pub(super) async fn has_source(pg: &PgPool, ws: Uuid, providers: &[String]) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM github_integrations WHERE workspace_id = $1)
               OR EXISTS(SELECT 1 FROM connections
                         WHERE workspace_id = $1 AND provider = ANY($2)) AS "yes!""#,
        ws,
        providers
    )
    .fetch_one(pg)
    .await
}

/// The webhook of a workspace and how its latest deliveries went. Never the secret's salt.
pub(super) struct Integration {
    pub(super) hook_id: Uuid,
    pub(super) delivered_at: Option<i64>,
    pub(super) last_delivery: Option<String>,
    pub(super) rejected_at: Option<i64>,
}

pub(super) async fn integration(pg: &PgPool, ws: Uuid) -> sqlx::Result<Option<Integration>> {
    sqlx::query_as!(
        Integration,
        r#"SELECT hook_id,
                  (extract(epoch FROM last_delivery_at) * 1000)::bigint AS "delivered_at?",
                  last_delivery,
                  (extract(epoch FROM rejected_at) * 1000)::bigint AS "rejected_at?"
           FROM github_integrations WHERE workspace_id = $1"#,
        ws
    )
    .fetch_optional(pg)
    .await
}

/// False when the workspace already has a webhook.
pub(super) async fn create(
    pg: &PgPool,
    ws: Uuid,
    hook: Uuid,
    salt: &[u8],
    by: Uuid,
) -> sqlx::Result<bool> {
    let made = sqlx::query!(
        "INSERT INTO github_integrations (workspace_id, hook_id, secret_salt, created_by)
         VALUES ($1, $2, $3, $4) ON CONFLICT (workspace_id) DO NOTHING",
        ws,
        hook,
        salt,
        by
    )
    .execute(pg)
    .await?;
    Ok(made.rows_affected() > 0)
}

/// Store a new salt: the webhook's id, `None` when the workspace has none.
pub(super) async fn resalt(pg: &PgPool, ws: Uuid, salt: &[u8]) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "UPDATE github_integrations SET secret_salt = $2, rotated_at = now(), rejected_at = NULL
         WHERE workspace_id = $1 RETURNING hook_id",
        ws,
        salt
    )
    .fetch_optional(pg)
    .await
}

/// False when the workspace has no webhook.
pub(super) async fn delete(pg: &PgPool, ws: Uuid) -> sqlx::Result<bool> {
    let gone = sqlx::query!(
        "DELETE FROM github_integrations WHERE workspace_id = $1",
        ws
    )
    .execute(pg)
    .await?;
    Ok(gone.rows_affected() > 0)
}

/// Drop the rules unless a connection of `provider` still uses them.
pub(super) async fn delete_unused_rules(pg: &PgPool, ws: Uuid, provider: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM github_team_rules WHERE workspace_id = $1 AND NOT EXISTS(
             SELECT 1 FROM connections WHERE workspace_id = $1 AND provider = $2)",
        ws,
        provider
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// What a delivery to a webhook is checked against.
pub(super) struct Hook {
    pub(super) workspace_id: Uuid,
    pub(super) secret_salt: Vec<u8>,
}

pub(super) async fn hook(pg: &PgPool, hook: Uuid) -> sqlx::Result<Option<Hook>> {
    sqlx::query_as!(
        Hook,
        "SELECT workspace_id, secret_salt FROM github_integrations WHERE hook_id = $1",
        hook
    )
    .fetch_optional(pg)
    .await
}

pub(super) async fn note_delivery(pg: &PgPool, ws: Uuid, what: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE github_integrations SET last_delivery_at = now(), last_delivery = $2
         WHERE workspace_id = $1",
        ws,
        what
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// Remember a badly signed delivery, at most once a minute.
pub(super) async fn note_rejected(pg: &PgPool, ws: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE github_integrations SET rejected_at = now()
             WHERE workspace_id = $1
               AND (rejected_at IS NULL OR rejected_at < now() - interval '1 minute')",
        ws
    )
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) async fn seen(conn: &mut PgConnection, ws: Uuid, hash: &[u8]) -> sqlx::Result<bool> {
    Ok(sqlx::query!(
        r#"SELECT EXISTS(SELECT 1 FROM github_deliveries
                                 WHERE workspace_id = $1 AND body_hash = $2) AS "seen!""#,
        ws,
        hash
    )
    .fetch_one(conn)
    .await?
    .seen)
}

/// Remember a handled delivery: false when it was already, or the webhook is gone.
pub(super) async fn record(conn: &mut PgConnection, ws: Uuid, hash: &[u8]) -> sqlx::Result<bool> {
    let recorded = sqlx::query!(
        "INSERT INTO github_deliveries (workspace_id, body_hash)
                 SELECT workspace_id, $2 FROM github_integrations WHERE workspace_id = $1
                 ON CONFLICT DO NOTHING",
        ws,
        hash
    )
    .execute(conn)
    .await?;
    Ok(recorded.rows_affected() > 0)
}
