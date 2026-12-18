//! The queries behind sign-in mails, their redemption and signing out.
//!
//! Owns: the SQL of `signin`. Not allowed: routes, limits or anything about a response.
use sqlx::PgPool;
use uuid::Uuid;

/// Is there an account or an open invitation for this address?
pub(super) async fn is_known(pg: &PgPool, email: &str) -> sqlx::Result<bool> {
    Ok(sqlx::query!(
        r#"SELECT (EXISTS(SELECT 1 FROM accounts WHERE email = $1 AND kind = 0)
                OR EXISTS(SELECT 1 FROM invitations WHERE email = $1 AND accepted_at IS NULL AND expires_at > now())) AS "known!""#,
        email
    )
    .fetch_one(pg)
    .await?
    .known)
}

/// What is stored of one mail: hashes only.
pub(super) struct Mail<'a> {
    pub(super) token_hash: Vec<u8>,
    pub(super) code_hash: Vec<u8>,
    pub(super) email: &'a str,
    pub(super) minutes: i32,
}

/// Store a sign-in mail, and retire all but the newest `keep` earlier ones of the address.
pub(super) async fn open_sign_in(pg: &PgPool, mail: Mail<'_>, keep: i64) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    sqlx::query!(
        r#"UPDATE magic_links SET used_at = now()
           WHERE email = $1 AND used_at IS NULL AND purpose = 'sign_in' AND token_hash NOT IN (
               SELECT token_hash FROM magic_links WHERE email = $1 AND used_at IS NULL
                 AND purpose = 'sign_in'
               ORDER BY created_at DESC LIMIT $2)"#,
        mail.email,
        keep
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO magic_links (token_hash, code_hash, email, expires_at) VALUES ($1, $2, $3, now() + make_interval(mins => $4))",
        mail.token_hash,
        mail.code_hash,
        mail.email,
        mail.minutes
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// The address of an account.
pub(super) async fn email(pg: &PgPool, account: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar!("SELECT email FROM accounts WHERE id = $1", account)
        .fetch_one(pg)
        .await
}

/// Use up every sign-in mail of the address.
pub(super) async fn retire_sign_ins(pg: &PgPool, email: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE magic_links SET used_at = now() WHERE email = $1 AND used_at IS NULL AND purpose = 'sign_in'",
        email
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// Spend the link of an open sign-in mail: the address it went to.
pub(super) async fn spend_link(pg: &PgPool, token_hash: Vec<u8>) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "UPDATE magic_links SET used_at = now() WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now() AND purpose = 'sign_in' RETURNING email",
        token_hash
    )
    .fetch_optional(pg)
    .await
}

pub(super) struct OpenCode {
    pub(super) token_hash: Vec<u8>,
    pub(super) code_hash: Option<Vec<u8>>,
}

/// Count one guess against every open code of the address and return them.
pub(super) async fn count_attempt(
    pg: &PgPool,
    email: &str,
    max: i16,
    purpose: &str,
) -> sqlx::Result<Vec<OpenCode>> {
    sqlx::query_as!(
        OpenCode,
        r#"UPDATE magic_links SET attempts = attempts + 1
           WHERE email = $1 AND used_at IS NULL AND expires_at > now() AND attempts < $2
             AND purpose = $3
           RETURNING token_hash, code_hash"#,
        email,
        max,
        purpose
    )
    .fetch_all(pg)
    .await
}

/// Claim one mail: a concurrent redemption of it gets nothing.
pub(super) async fn claim(pg: &PgPool, token_hash: Vec<u8>) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "UPDATE magic_links SET used_at = now() WHERE token_hash = $1 AND used_at IS NULL RETURNING email",
        token_hash
    )
    .fetch_optional(pg)
    .await
}

/// Is this mail's row still open, and the newest of its address and purpose?
pub(super) async fn still_wanted(pg: &PgPool, token_hash: &[u8]) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM magic_links m
             WHERE m.token_hash = $1 AND m.used_at IS NULL AND m.expires_at > now()
               AND NOT EXISTS(SELECT 1 FROM magic_links n
                   WHERE n.email = m.email AND n.purpose = m.purpose AND n.created_at > m.created_at))",
    )
    .bind(token_hash)
    .fetch_one(pg)
    .await
}

/// The address of an open sign-in link, without spending it.
pub(super) async fn link_email(pg: &PgPool, token_hash: Vec<u8>) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT email FROM magic_links WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now() AND purpose = 'sign_in'",
        token_hash
    )
    .fetch_optional(pg)
    .await
}

/// False when `account` has no such session.
pub(super) async fn delete_session(
    pg: &PgPool,
    session: Uuid,
    account: Uuid,
) -> sqlx::Result<bool> {
    // A device that is signed out on purpose must not sign itself back in: its restore key goes
    // with it. A session that merely expires keeps it.
    sqlx::query_scalar(
        "WITH gone AS (
             DELETE FROM api_tokens WHERE id = $1 AND account_id = $2 AND kind = 'session'
             RETURNING restore_key_id),
         key AS (
             DELETE FROM credentials
             WHERE kind = 'restore' AND id IN (SELECT restore_key_id FROM gone))
         SELECT EXISTS(SELECT 1 FROM gone)",
    )
    .bind(session)
    .bind(account)
    .fetch_one(pg)
    .await
}

pub(super) async fn workspaces_of(pg: &PgPool, account: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT workspace_id FROM workspace_members WHERE account_id = $1",
        account
    )
    .fetch_all(pg)
    .await
}

/// Store a deletion code; earlier ones of the address stop working.
pub(super) async fn open_erase(pg: &PgPool, mail: Mail<'_>, purpose: &str) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    sqlx::query!(
        "UPDATE magic_links SET used_at = now() WHERE email = $1 AND used_at IS NULL AND purpose = 'erase'",
        mail.email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO magic_links (token_hash, code_hash, email, expires_at, purpose)
         VALUES ($1, $2, $3, now() + make_interval(mins => $4), $5)",
        mail.token_hash,
        mail.code_hash,
        mail.email,
        mail.minutes,
        purpose
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// Use up every deletion code of the address.
pub(super) async fn retire_erase_codes(pg: &PgPool, email: &str) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE magic_links SET used_at = now() WHERE email = $1 AND used_at IS NULL AND purpose = 'erase'",
        email
    )
    .execute(pg)
    .await?;
    Ok(())
}

/// Delete sign-in mails and counters older than a day, and dead sessions.
pub(super) async fn delete_expired(pg: &PgPool) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM magic_links WHERE expires_at < now() - interval '1 day'")
        .execute(pg)
        .await?;
    sqlx::query!("DELETE FROM auth_throttle WHERE window_start < now() - interval '1 day'")
        .execute(pg)
        .await?;
    sqlx::query!("DELETE FROM api_tokens WHERE kind = 'session' AND expires_at < now()")
        .execute(pg)
        .await?;
    Ok(())
}

pub(super) async fn email_of(pg: &PgPool, account: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT email FROM accounts WHERE id = $1")
        .bind(account)
        .fetch_one(pg)
        .await
}
