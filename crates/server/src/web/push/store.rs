//! The queries behind push registration and preferences.
//!
//! Owns: the SQL of `push` (`push_devices`, `push_prefs`). Not allowed: routes, or pushing.
use sqlx::PgPool;
use uuid::Uuid;

pub(super) async fn is_registered(pg: &PgPool, session: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM push_devices WHERE session_id = $1)")
        .bind(session)
        .fetch_one(pg)
        .await
}

pub(super) struct Registration<'a> {
    pub(super) session: Uuid,
    pub(super) account: Uuid,
    pub(super) platform: &'a str,
    pub(super) token: &'a str,
    pub(super) sandbox: bool,
}

/// Keep a session's device, taking its token from any other session.
pub(super) async fn register(pg: &PgPool, r: Registration<'_>) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    // A phone that signed in again, as someone else perhaps, is no longer the old session's.
    sqlx::query("DELETE FROM push_devices WHERE platform = $1 AND token = $2 AND session_id <> $3")
        .bind(r.platform)
        .bind(r.token)
        .bind(r.session)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO push_devices (session_id, account_id, platform, token, sandbox)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (session_id) DO UPDATE
         SET platform = EXCLUDED.platform, token = EXCLUDED.token, sandbox = EXCLUDED.sandbox",
    )
    .bind(r.session)
    .bind(r.account)
    .bind(r.platform)
    .bind(r.token)
    .bind(r.sandbox)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

pub(super) async fn forget(pg: &PgPool, session: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM push_devices WHERE session_id = $1")
        .bind(session)
        .execute(pg)
        .await?;
    Ok(())
}

pub(super) async fn set_kinds(pg: &PgPool, ws: Uuid, user: Uuid, kinds: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO push_prefs (workspace_id, user_id, kinds) VALUES ($1, $2, $3)
         ON CONFLICT (workspace_id, user_id) DO UPDATE SET kinds = EXCLUDED.kinds",
    )
    .bind(ws)
    .bind(user)
    .bind(kinds)
    .execute(pg)
    .await?;
    Ok(())
}
