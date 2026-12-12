//! Every query of the teams' choices of resources.
//!
//! Owns: the rows of `team_resources`; what `connection_streams` lists for them.
//! Not allowed: deciding what may be chosen.
use sqlx::PgPool;
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

/// What one team chose.
pub(super) struct Chosen {
    pub team_id: Uuid,
    pub resources: Vec<String>,
}

pub(super) async fn chosen(pg: &PgPool, ws: Uuid, provider: &str) -> sqlx::Result<Vec<Chosen>> {
    sqlx::query_as!(
        Chosen,
        "SELECT team_id, resources FROM team_resources WHERE workspace_id = $1 AND provider = $2",
        ws,
        provider
    )
    .fetch_all(pg)
    .await
}

pub(super) async fn team_ids(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM entities WHERE workspace_id = $1 AND model = 'team'",
        ws
    )
    .fetch_all(pg)
    .await
}

pub(super) async fn known(pg: &PgPool, ws: Uuid, provider: &str) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar!(
        r#"SELECT DISTINCT r AS "r!" FROM (
               SELECT s.stream AS r FROM connection_streams s
               JOIN connections c ON c.id = s.connection_id
               WHERE c.workspace_id = $1 AND c.provider = $2
               UNION
               SELECT unnest(resources) FROM team_resources
               WHERE workspace_id = $1 AND provider = $2
           ) known ORDER BY 1"#,
        ws,
        provider
    )
    .fetch_all(pg)
    .await
}

pub(super) async fn labels(
    pg: &PgPool,
    ws: Uuid,
    provider: &str,
) -> sqlx::Result<BTreeMap<String, String>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (s.stream) s.stream, s.label FROM connection_streams s
         JOIN connections c ON c.id = s.connection_id
         WHERE c.workspace_id = $1 AND c.provider = $2 AND s.label IS NOT NULL
         ORDER BY s.stream",
    )
    .bind(ws)
    .bind(provider)
    .fetch_all(pg)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The resources the workspace's live connections of `provider` read now.
pub(super) async fn listed(pg: &PgPool, ws: Uuid, provider: &str) -> sqlx::Result<HashSet<String>> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT s.stream FROM connection_streams s
         JOIN connections c ON c.id = s.connection_id
         WHERE c.workspace_id = $1 AND c.provider = $2 AND c.revoked_at IS NULL",
    )
    .bind(ws)
    .bind(provider)
    .fetch_all(pg)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The teams that chose resources of `provider` and left `resource` out.
pub(super) async fn teams_left_out(
    pg: &PgPool,
    ws: Uuid,
    provider: &str,
    resource: &str,
) -> sqlx::Result<HashSet<Uuid>> {
    let teams = sqlx::query_scalar!(
        "SELECT team_id FROM team_resources
         WHERE workspace_id = $1 AND provider = $2
           AND NOT EXISTS (SELECT 1 FROM unnest(resources) r WHERE lower(r) = lower($3))",
        ws,
        provider,
        resource
    )
    .fetch_all(pg)
    .await?;
    Ok(teams.into_iter().collect())
}

/// The team takes all of them again.
pub(super) async fn clear(pg: &PgPool, ws: Uuid, provider: &str, team: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM team_resources
                 WHERE workspace_id = $1 AND provider = $2 AND team_id = $3",
        ws,
        provider,
        team
    )
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) async fn keep(
    pg: &PgPool,
    ws: Uuid,
    provider: &str,
    team: Uuid,
    names: &[String],
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO team_resources (workspace_id, provider, team_id, resources, updated_by)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (workspace_id, provider, team_id)
                 DO UPDATE SET resources = $4, updated_by = $5, updated_at = now()",
        ws,
        provider,
        team,
        names,
        by
    )
    .execute(pg)
    .await?;
    Ok(())
}
