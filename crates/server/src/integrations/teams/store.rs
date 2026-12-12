//! The queries behind Teams.
//!
//! Owns: the SQL of `teams` (`teams_channels`, its rows of `connection_streams`; `connections`,
//! read only). Not allowed: calling Microsoft, or deciding what an activity does.
use connectors::teams::Channel;
use sqlx::PgPool;
use uuid::Uuid;

/// The live connection of a tenant.
pub(super) async fn connection_of(pg: &PgPool, tenant: &str) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM connections
         WHERE provider = 'teams' AND external_id = $1 AND revoked_at IS NULL",
    )
    .bind(tenant)
    .fetch_optional(pg)
    .await
}

pub(super) async fn rename_team(
    pg: &PgPool,
    connection: Uuid,
    team: &str,
    name: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE teams_channels SET team_name = $3
                     WHERE connection_id = $1 AND team = $2",
    )
    .bind(connection)
    .bind(team)
    .bind(name)
    .execute(pg)
    .await?;
    Ok(())
}

/// Keep a channel of a team, or what is new about it.
pub(super) async fn keep_channel(
    pg: &PgPool,
    connection: Uuid,
    team: &str,
    team_name: Option<&str>,
    ch: &Channel,
    service_url: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO teams_channels
             (connection_id, channel, team, team_name, channel_name, service_url)
         VALUES ($1, $2, $3,
                 -- A channel listed or made later takes the team's name already known.
                 coalesce($4, (SELECT team_name FROM teams_channels
                               WHERE connection_id = $1 AND team = $3 AND team_name IS NOT NULL
                               LIMIT 1)),
                 $5, $6)
         ON CONFLICT (connection_id, channel) DO UPDATE SET
             team = $3,
             team_name = coalesce($4, teams_channels.team_name),
             channel_name = coalesce($5, teams_channels.channel_name),
             service_url = $6,
             seen_at = now()",
    )
    .bind(connection)
    .bind(&ch.id)
    .bind(team)
    .bind(team_name)
    .bind(ch.name.as_deref())
    .bind(service_url)
    .execute(pg)
    .await?;
    Ok(())
}

/// Offer a kept channel to be chosen.
pub(super) async fn offer_channel(
    pg: &PgPool,
    connection: Uuid,
    channel: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO connection_streams (connection_id, stream, label)
         SELECT connection_id, channel,
                coalesce(team_name, 'Team') || ' › '
                || coalesce(channel_name,
                            CASE WHEN channel = team THEN 'General' ELSE 'Channel' END)
         FROM teams_channels WHERE connection_id = $1 AND channel = $2
         ON CONFLICT DO NOTHING",
    )
    .bind(connection)
    .bind(channel)
    .execute(pg)
    .await?;
    Ok(())
}

pub(super) async fn relabel(pg: &PgPool, connection: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE connection_streams s
         SET label = coalesce(t.team_name, 'Team') || ' › '
                     || coalesce(t.channel_name,
                                 CASE WHEN t.channel = t.team THEN 'General' ELSE 'Channel' END)
         FROM teams_channels t
         WHERE s.connection_id = $1 AND t.connection_id = $1 AND s.stream = t.channel",
    )
    .bind(connection)
    .execute(pg)
    .await?;
    Ok(())
}

/// The channels of `team` that were forgotten.
pub(super) async fn drop_team(
    pg: &PgPool,
    connection: Uuid,
    team: &str,
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "DELETE FROM teams_channels WHERE connection_id = $1 AND team = $2 RETURNING channel",
    )
    .bind(connection)
    .bind(team)
    .fetch_all(pg)
    .await
}

pub(super) async fn drop_channel(
    pg: &PgPool,
    connection: Uuid,
    channel: &str,
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "DELETE FROM teams_channels WHERE connection_id = $1 AND channel = $2 RETURNING channel",
    )
    .bind(connection)
    .bind(channel)
    .fetch_all(pg)
    .await
}

pub(super) async fn drop_streams(
    pg: &PgPool,
    connection: Uuid,
    channels: &[String],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM connection_streams WHERE connection_id = $1 AND stream = ANY($2)")
        .bind(connection)
        .bind(channels)
        .execute(pg)
        .await?;
    Ok(())
}

/// Whether the workspace still has this connection.
pub(super) async fn is_live(pg: &PgPool, connection: Uuid, ws: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM connections
         WHERE id = $1 AND workspace_id = $2 AND provider = 'teams' AND revoked_at IS NULL",
    )
    .bind(connection)
    .bind(ws)
    .fetch_optional(pg)
    .await
}

/// Where the bot posts to a channel it is still in.
pub(super) async fn service_url(
    pg: &PgPool,
    connection: Uuid,
    channel: &str,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT service_url FROM teams_channels WHERE connection_id = $1 AND channel = $2",
    )
    .bind(connection)
    .bind(channel)
    .fetch_optional(pg)
    .await
}
