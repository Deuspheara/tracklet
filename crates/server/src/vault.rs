//! The token vault (ADR 0031): the tokens connectors keep, sealed with AES-256-GCM under the
//! vault's own versioned key (`TOKEN_VAULT_KEYS_FILE`), one row per connection in
//! `connector_tokens`. Refreshing takes the connection's lock, so a rotating refresh token is
//! spent once however many replicas ask; a refused grant erases the tokens and revokes the
//! connection. Connectors reach it through `connectors::TokenStore`, bound to one connection.
//!
//! Every write of a connection's tokens holds its lock (`lock`): a refresh, a reconnect, a revoke
//! and `integrations::release` never cross, so a refresh cannot bring back tokens just erased or
//! overwrite a pair a reconnect just kept.
//!
//! Owns: `VaultKeys`, `Vault`, `lock`, `store`, `held_in`, `revoke`, `revoke_in`, `reseal_all`.
//! Tables: `connector_tokens`.
//! Not allowed: a token in a log line, an error, an answer or a Temporal payload; resealing outside
//! the lock (a plain read could write back a refresh token already spent).
use async_trait::async_trait;
use aws_lc_rs::aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use connectors::{ConnectionRef, ConnectorError, Held, Refresh, Secret, TokenStore, Tokens};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

/// Longest a refresh may hold the connection's lock: above the provider call's own timeout.
const LOCK_TIMEOUT: &str = "10s";
const STATEMENT_TIMEOUT: &str = "45s";
const IDLE_TIMEOUT: &str = "60s";
/// Largest sealed pair accepted (tokens are a few hundred bytes).
const MAX_SEALED: usize = 16 * 1024;

/// The vault's keys by version; the highest seals, every one opens.
#[derive(Clone)]
pub struct VaultKeys(Vec<(i32, [u8; 32])>);

impl std::fmt::Debug for VaultKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let versions: Vec<i32> = self.0.iter().map(|k| k.0).collect();
        write!(f, "VaultKeys(versions {versions:?}, [redacted])")
    }
}

impl VaultKeys {
    /// `<version>:<base64 of 32 bytes>`, comma-separated. Refuses repeated versions or keys.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut keys: Vec<(i32, [u8; 32])> = vec![];
        for part in text
            .split([',', '\n'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            let (version, key) = part
                .split_once(':')
                .ok_or("write each vault key as <version>:<base64>")?;
            let version: i32 = version
                .trim()
                .parse()
                .ok()
                .filter(|v| *v > 0)
                .ok_or("a vault key's version must be a positive number")?;
            let bytes = STANDARD
                .decode(key.trim())
                .map_err(|_| "a vault key is not base64")?;
            let key: [u8; 32] = bytes
                .try_into()
                .map_err(|_| "a vault key must be 32 bytes (openssl rand -base64 32)")?;
            if keys.iter().any(|(v, k)| *v == version || *k == key) {
                return Err("a vault key or version is listed twice".into());
            }
            keys.push((version, key));
        }
        if keys.is_empty() {
            return Err("no vault key".into());
        }
        keys.sort_by_key(|k| std::cmp::Reverse(k.0));
        Ok(Self(keys))
    }

    pub fn current(&self) -> i32 {
        self.0[0].0
    }

    fn key(&self, version: i32) -> Option<RandomizedNonceKey> {
        let (_, bytes) = self.0.iter().find(|(v, _)| *v == version)?;
        RandomizedNonceKey::new(&AES_256_GCM, bytes).ok()
    }
}

/// What binds a sealed value to its row: each part length-prefixed.
fn aad(connection: Uuid, provider: &str, version: i32) -> Vec<u8> {
    let mut out = vec![];
    for part in [
        b"tracklet-vault/1".as_slice(),
        connection.as_bytes(),
        provider.as_bytes(),
        &version.to_be_bytes(),
    ] {
        out.extend_from_slice(&(part.len() as u32).to_be_bytes());
        out.extend_from_slice(part);
    }
    out
}

#[derive(Serialize)]
struct PlainOut<'a> {
    a: &'a str,
    r: Option<&'a str>,
}

#[derive(Deserialize)]
struct PlainIn {
    a: Secret,
    r: Option<Secret>,
}

/// A sealed pair: version, nonce, ciphertext with its tag.
pub struct Sealed {
    pub version: i32,
    pub nonce: Vec<u8>,
    pub sealed: Vec<u8>,
}

pub fn seal(
    keys: &VaultKeys,
    connection: Uuid,
    provider: &str,
    t: &Tokens,
) -> anyhow::Result<Sealed> {
    let plain = PlainOut {
        a: t.access.expose(),
        r: t.refresh.as_ref().map(Secret::expose),
    };
    seal_bytes(keys, connection, provider, serde_json::to_vec(&plain)?)
}

/// `plain`, sealed for the row `row` used as `what`.
pub fn seal_bytes(
    keys: &VaultKeys,
    row: Uuid,
    what: &str,
    mut plain: Vec<u8>,
) -> anyhow::Result<Sealed> {
    let version = keys.current();
    let key = keys
        .key(version)
        .ok_or_else(|| anyhow::anyhow!("no vault key"))?;
    let nonce = key
        .seal_in_place_append_tag(Aad::from(aad(row, what, version)), &mut plain)
        .map_err(|_| anyhow::anyhow!("the vault could not seal"))?;
    Ok(Sealed {
        version,
        nonce: nonce.as_ref().to_vec(),
        sealed: plain,
    })
}

/// What `seal_bytes` sealed for this row and use, or `None`.
pub fn open_bytes(keys: &VaultKeys, row: Uuid, what: &str, s: &Sealed) -> Option<Vec<u8>> {
    if s.sealed.len() > MAX_SEALED {
        return None;
    }
    let key = keys.key(s.version)?;
    let nonce: [u8; NONCE_LEN] = s.nonce.as_slice().try_into().ok()?;
    let mut buffer = s.sealed.clone();
    let length = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad(row, what, s.version)),
            &mut buffer,
        )
        .ok()?
        .len();
    buffer.truncate(length);
    Some(buffer)
}

/// The pair in `s`, or `None` when it does not open (another row, another key, changed bytes).
pub fn open(
    keys: &VaultKeys,
    connection: Uuid,
    provider: &str,
    s: &Sealed,
    expires_at_ms: Option<i64>,
) -> Option<Tokens> {
    let mut buffer = open_bytes(keys, connection, provider, s)?;
    let read: Option<PlainIn> = serde_json::from_slice(&buffer).ok();
    buffer.fill(0);
    let read = read?;
    Some(Tokens {
        access: read.a,
        refresh: read.r,
        expires_at_ms,
    })
}

/// Take the lock of `connection`'s tokens for the rest of `tx`.
pub async fn lock(tx: &mut sqlx::PgConnection, connection: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        r#"SELECT pg_advisory_xact_lock(hashtextextended('vault:' || $1::text, 0))::text AS "locked""#,
        connection.to_string()
    )
    .fetch_one(tx)
    .await?;
    Ok(())
}

/// The tokens `connection` holds now, read in `tx` (whose caller holds the lock), with no side
/// effect: `None` when it has none or they do not open.
pub async fn held_in(
    tx: &mut sqlx::PgConnection,
    keys: &VaultKeys,
    connection: Uuid,
    provider: &str,
) -> sqlx::Result<Option<Tokens>> {
    let found = sqlx::query!(
        r#"SELECT key_version, nonce, sealed,
                  (extract(epoch FROM expires_at) * 1000)::bigint AS "expires?"
           FROM connector_tokens WHERE connection_id = $1"#,
        connection
    )
    .fetch_optional(tx)
    .await?;
    Ok(found.and_then(|f| {
        let sealed = Sealed {
            version: f.key_version,
            nonce: f.nonce,
            sealed: f.sealed,
        };
        open(keys, connection, provider, &sealed, f.expires)
    }))
}

/// Keep `tokens` for `connection`, replacing what it had.
pub async fn store(
    tx: &mut sqlx::PgConnection,
    keys: &VaultKeys,
    connection: Uuid,
    provider: &str,
    tokens: &Tokens,
) -> anyhow::Result<()> {
    let s = seal(keys, connection, provider, tokens)?;
    sqlx::query!(
        "INSERT INTO connector_tokens (connection_id, key_version, nonce, sealed, expires_at)
         VALUES ($1, $2, $3, $4, to_timestamp($5::float8 / 1000))
         ON CONFLICT (connection_id) DO UPDATE SET key_version = $2, nonce = $3, sealed = $4,
             expires_at = to_timestamp($5::float8 / 1000), generation = connector_tokens.generation + 1,
             refreshed_at = now()",
        connection,
        s.version,
        s.nonce,
        s.sealed,
        tokens.expires_at_ms.map(|ms| ms as f64)
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The vault for connectors: the server's pool and keys.
pub struct Vault {
    pg: PgPool,
    keys: VaultKeys,
}

fn unavailable(e: impl std::fmt::Display) -> ConnectorError {
    ConnectorError::Unavailable(format!("the vault: {e}"))
}

/// The connection `c` names, checked to be written right.
fn connection_of(c: &ConnectionRef) -> connectors::Result<Uuid> {
    c.local_id
        .as_deref()
        .and_then(|l| Uuid::parse_str(l).ok())
        .ok_or_else(|| ConnectorError::Invalid("the connection has no Tracklet id".into()))
}

struct Row {
    version: i32,
    nonce: Vec<u8>,
    sealed: Vec<u8>,
    generation: i64,
    expires: Option<i64>,
}

impl Vault {
    pub fn new(pg: PgPool, keys: VaultKeys) -> Self {
        Self { pg, keys }
    }

    /// The row of `connection`, only for a live connection of `provider`.
    async fn row(
        &self,
        tx: &mut sqlx::PgConnection,
        connection: Uuid,
        provider: &str,
    ) -> sqlx::Result<Option<Row>> {
        let found = sqlx::query!(
            r#"SELECT t.key_version, t.nonce, t.sealed, t.generation,
                      (extract(epoch FROM t.expires_at) * 1000)::bigint AS "expires?"
               FROM connector_tokens t JOIN connections c ON c.id = t.connection_id
               WHERE t.connection_id = $1 AND c.provider = $2 AND c.revoked_at IS NULL"#,
            connection,
            provider
        )
        .fetch_optional(&mut *tx)
        .await?;
        Ok(found.map(|r| Row {
            version: r.key_version,
            nonce: r.nonce,
            sealed: r.sealed,
            generation: r.generation,
            expires: r.expires,
        }))
    }

    /// Open `row`; `None` when no key opens it.
    fn opened(&self, connection: Uuid, provider: &str, row: Row) -> Option<Held> {
        let sealed = Sealed {
            version: row.version,
            nonce: row.nonce,
            sealed: row.sealed,
        };
        let tokens = open(&self.keys, connection, provider, &sealed, row.expires)?;
        Some(Held {
            tokens,
            generation: row.generation,
        })
    }
}

/// A row that no key opens asks for a new sign-in.
const UNREADABLE: &str = "the stored sign-in cannot be read: connect again";

/// Erase a connection's tokens and mark it revoked, saying why, under its lock.
pub async fn revoke(pg: &PgPool, connection: Uuid, why: &str) -> sqlx::Result<()> {
    let mut tx = pg.begin().await?;
    // Never waits long: whoever holds the lock (a release) is erasing the tokens already.
    sqlx::query("SELECT set_config('lock_timeout', $1, true)")
        .bind(LOCK_TIMEOUT)
        .execute(&mut *tx)
        .await?;
    lock(&mut tx, connection).await?;
    revoke_in(&mut tx, connection, why).await?;
    tx.commit().await
}

/// The same, in `tx`, whose caller holds the lock.
pub async fn revoke_in(
    tx: &mut sqlx::PgConnection,
    connection: Uuid,
    why: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM connector_tokens WHERE connection_id = $1",
        connection
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE connections SET revoked_at = coalesce(revoked_at, now()), problem = $2 WHERE id = $1",
        connection,
        why
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

#[async_trait]
impl TokenStore for Vault {
    async fn read(&self, c: &ConnectionRef) -> connectors::Result<Held> {
        let connection = connection_of(c)?;
        let mut conn = self.pg.acquire().await.map_err(unavailable)?;
        match self
            .row(&mut conn, connection, c.provider.name())
            .await
            .map_err(unavailable)?
        {
            Some(row) => match self.opened(connection, c.provider.name(), row) {
                Some(held) => Ok(held),
                None => {
                    tracing::error!(%connection, "a vault row does not open");
                    drop(conn);
                    revoke(&self.pg, connection, UNREADABLE)
                        .await
                        .map_err(unavailable)?;
                    Err(ConnectorError::Revoked)
                }
            },
            None => Err(ConnectorError::Revoked),
        }
    }

    async fn refresh(
        &self,
        c: &ConnectionRef,
        stale: i64,
        how: &dyn Refresh,
    ) -> connectors::Result<Held> {
        let connection = connection_of(c)?;
        let provider = c.provider.name();
        let mut tx = self.pg.begin().await.map_err(unavailable)?;
        for (setting, value) in [
            ("lock_timeout", LOCK_TIMEOUT),
            ("statement_timeout", STATEMENT_TIMEOUT),
            ("idle_in_transaction_session_timeout", IDLE_TIMEOUT),
        ] {
            sqlx::query("SELECT set_config($1, $2, true)")
                .bind(setting)
                .bind(value)
                .execute(&mut *tx)
                .await
                .map_err(unavailable)?;
        }
        if lock(&mut tx, connection).await.is_err() {
            // Someone else is refreshing: what they store is read once they are done.
            drop(tx);
            return self.read(c).await;
        }
        let Some(row) = self
            .row(&mut tx, connection, provider)
            .await
            .map_err(unavailable)?
        else {
            return Err(ConnectorError::Revoked);
        };
        let generation = row.generation;
        let Some(held) = self.opened(connection, provider, row) else {
            tracing::error!(%connection, "a vault row does not open");
            revoke_in(&mut tx, connection, UNREADABLE)
                .await
                .map_err(unavailable)?;
            tx.commit().await.map_err(unavailable)?;
            return Err(ConnectorError::Revoked);
        };
        if generation != stale {
            return Ok(held);
        }
        match how.refresh(&held.tokens).await {
            Ok(tokens) => {
                // Only over the pair that was refreshed: under the lock nothing else wrote it,
                // and a connection released meanwhile has no row left to update.
                let s = seal(&self.keys, connection, provider, &tokens).map_err(unavailable)?;
                let written = sqlx::query!(
                    "UPDATE connector_tokens SET key_version = $3, nonce = $4, sealed = $5,
                         expires_at = to_timestamp($6::float8 / 1000), generation = generation + 1,
                         refreshed_at = now()
                     WHERE connection_id = $1 AND generation = $2",
                    connection,
                    generation,
                    s.version,
                    s.nonce,
                    s.sealed,
                    tokens.expires_at_ms.map(|ms| ms as f64)
                )
                .execute(&mut *tx)
                .await
                .map_err(unavailable)?;
                if written.rows_affected() == 0 {
                    tracing::warn!(%connection, "refreshed tokens had no row left to keep them");
                    return Err(ConnectorError::Revoked);
                }
                if let Err(e) = tx.commit().await {
                    // The provider rotated the token; this one is lost if the commit did not land.
                    tracing::error!(%connection, error = %e, "refreshed tokens may be lost in flight");
                    return Err(unavailable(e));
                }
                Ok(Held {
                    tokens,
                    generation: generation + 1,
                })
            }
            Err(ConnectorError::Revoked) => {
                tracing::info!(%connection, %provider, "the provider refused the grant");
                let why = "the sign-in was withdrawn: connect again";
                revoke_in(&mut tx, connection, why)
                    .await
                    .map_err(unavailable)?;
                tx.commit().await.map_err(unavailable)?;
                Err(ConnectorError::Revoked)
            }
            Err(e) => Err(e),
        }
    }
}

/// Seal every row again under the newest key, each under its connection's lock. Answers how many.
pub async fn reseal_all(pg: &PgPool, keys: &VaultKeys) -> anyhow::Result<usize> {
    let rows = sqlx::query!(
        "SELECT t.connection_id, c.provider FROM connector_tokens t
         JOIN connections c ON c.id = t.connection_id WHERE t.key_version <> $1",
        keys.current()
    )
    .fetch_all(pg)
    .await?;
    let mut done = 0;
    for r in rows {
        let mut tx = pg.begin().await?;
        lock(&mut tx, r.connection_id).await?;
        let found = sqlx::query!(
            r#"SELECT key_version, nonce, sealed,
                      (extract(epoch FROM expires_at) * 1000)::bigint AS "expires?"
               FROM connector_tokens WHERE connection_id = $1"#,
            r.connection_id
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(found) = found else { continue };
        let sealed = Sealed {
            version: found.key_version,
            nonce: found.nonce,
            sealed: found.sealed,
        };
        let Some(tokens) = open(keys, r.connection_id, &r.provider, &sealed, found.expires) else {
            tracing::warn!(connection = %r.connection_id, "a vault row does not open: left as is");
            continue;
        };
        store(&mut tx, keys, r.connection_id, &r.provider, &tokens).await?;
        tx.commit().await?;
        done += 1;
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> VaultKeys {
        VaultKeys::parse(text).unwrap()
    }

    const K1: &str = "1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    const K2: &str = "2:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";

    fn tokens() -> Tokens {
        Tokens {
            access: Secret::new("access-1"),
            refresh: Some(Secret::new("refresh-1")),
            expires_at_ms: Some(5),
        }
    }

    #[test]
    fn a_sealed_pair_opens_only_on_its_own_row() {
        let k = keys(&format!("{K1},{K2}"));
        assert_eq!(k.current(), 2);
        let (c, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let s = seal(&k, c, "gitlab", &tokens()).unwrap();
        assert_eq!(s.version, 2);
        assert!(!String::from_utf8_lossy(&s.sealed).contains("access-1"));
        assert_eq!(open(&k, c, "gitlab", &s, Some(5)), Some(tokens()));
        assert_eq!(open(&k, other, "gitlab", &s, Some(5)), None);
        assert_eq!(open(&k, c, "slack", &s, Some(5)), None);
        let relabelled = Sealed { version: 1, ..s };
        assert_eq!(open(&k, c, "gitlab", &relabelled, Some(5)), None);
        // Each seal takes a fresh nonce.
        let again = seal(&k, c, "gitlab", &tokens()).unwrap();
        let first = seal(&k, c, "gitlab", &tokens()).unwrap();
        assert_ne!(again.nonce, first.nonce);
        // An older key still opens what it sealed; a vault without it does not.
        let old = seal(&keys(K1), c, "gitlab", &tokens()).unwrap();
        assert_eq!(open(&k, c, "gitlab", &old, Some(5)), Some(tokens()));
        assert_eq!(open(&keys(K2), c, "gitlab", &old, Some(5)), None);
    }

    #[test]
    fn keys_are_checked() {
        assert!(VaultKeys::parse("").is_err());
        assert!(VaultKeys::parse("1:AAAA").is_err());
        assert!(VaultKeys::parse(&format!("{K1},{K1}")).is_err());
        let same_key = K2.replacen('2', "3", 1);
        assert!(VaultKeys::parse(&format!("{K2},{same_key}")).is_err());
        assert!(VaultKeys::parse("0:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=").is_err());
        let shown = format!("{:?}", keys(K1));
        assert!(!shown.contains("AAAA"), "{shown}");
    }
}
