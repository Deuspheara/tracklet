//! Two-step verification: once on, a mailed code or link no longer opens a session by itself; a
//! code of an authenticator app, or a recovery code, is asked too. A passkey (checked by the
//! device with a fingerprint or screen lock) stays enough on its own; an Android restore key,
//! which no one is asked to confirm, does not sign such an account in.
//!
//! The shared secret is sealed by the token vault, so a server without `TOKEN_VAULT_KEYS_FILE`
//! does not offer this. Recovery codes are kept hashed and work once. Every code is tried within
//! limits per sign-in, per account and per day.
//! Owns: `status`, `setup`, `confirm`, `new_codes`, `disable`, `challenge`, `answer`,
//! `enabled`, `disable_for`, `reseal_all`, `prune`. Depends on: `vault`, `throttle`, `passkeys` (whether the
//! session signed in just now), `mail` (telling the person). Not allowed: routes.
mod store;
mod totp;

use crate::{
    AppState,
    error::{ApiError, ApiResult},
    i18n::Lang,
    mail, mail_count, passkeys,
    state::{hash_token, new_token},
    throttle,
    vault::{self, Sealed, VaultKeys},
};
use sqlx::PgPool;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// What binds the sealed secret to its use.
const SEALED_AS: &str = "second-factor";
/// How long a sign-in waits for its second step.
const WAITS_FOR: Duration = Duration::from_secs(5 * 60);
/// Codes tried on one sign-in.
const MOST_TRIES: i16 = 5;
const CODES: usize = 10;
const CODE_LEN: usize = 10;
/// 32 characters without the confusable 0/O and 1/I: 10 of them are 50 bits.
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const DAY_SECS: u32 = 24 * 60 * 60;

pub struct Status {
    /// Whether this server can offer it.
    pub available: bool,
    pub enabled: bool,
    pub recovery_codes_left: i64,
}

/// What an authenticator app is given: the secret to type, or the address to scan.
pub struct Setup {
    pub secret: String,
    pub uri: String,
}

fn keys(st: &AppState) -> ApiResult<&VaultKeys> {
    st.cfg
        .vault_keys
        .as_ref()
        .ok_or_else(|| ApiError::bad("this server has no two-step verification"))
}

fn wrong() -> ApiError {
    ApiError::bad("invalid or expired code")
}

pub async fn status(st: &AppState, account: Uuid) -> ApiResult<Status> {
    Ok(Status {
        available: st.cfg.vault_keys.is_some(),
        enabled: store::enabled(&st.pg, account).await?,
        recovery_codes_left: store::codes_left(&st.pg, account).await?,
    })
}

async fn require_recent_sign_in(st: &AppState, session: Uuid) -> ApiResult<()> {
    if passkeys::may_add(st, session).await? {
        return Ok(());
    }
    Err(ApiError::forbidden(
        "sign in again to change two-step verification",
    ))
}

/// Make a new secret. Nothing changes until a code of it is confirmed.
pub async fn setup(st: &AppState, account: Uuid, session: Uuid) -> ApiResult<Setup> {
    require_recent_sign_in(st, session).await?;
    let keys = keys(st)?;
    // 20 bytes, the length of the hash; a v4 uuid has 122 random bits.
    let mut secret = Uuid::new_v4().into_bytes().to_vec();
    secret.extend_from_slice(&Uuid::new_v4().as_bytes()[..4]);
    let sealed =
        vault::seal_bytes(keys, account, SEALED_AS, secret.clone()).map_err(ApiError::internal)?;
    if !store::put_pending(&st.pg, account, sealed).await? {
        return Err(ApiError::bad("two-step verification is already on"));
    }
    let secret = totp::base32(&secret);
    let email = store::email(&st.pg, account).await?;
    let label: String = url::form_urlencoded::byte_serialize(email.as_bytes()).collect();
    let uri = format!("otpauth://totp/Tracklet:{label}?secret={secret}&issuer=Tracklet");
    Ok(Setup { secret, uri })
}

/// Turn it on with a first code of the new secret: the recovery codes, shown this once.
pub async fn confirm(
    st: &AppState,
    account: Uuid,
    session: Uuid,
    code: &str,
    lang: Lang,
) -> ApiResult<Vec<String>> {
    require_recent_sign_in(st, session).await?;
    let found = store::totp(&st.pg, account)
        .await?
        .filter(|t| !t.confirmed)
        .ok_or_else(|| ApiError::bad("start the setup again"))?;
    limit(st, account).await?;
    if !app_code(st, account, found, &normalize(code)).await? {
        return Err(wrong());
    }
    let codes = replace_codes(st, account).await?;
    tell(st, account, true, lang).await;
    Ok(codes)
}

/// New recovery codes in place of the old ones, against a current code.
pub async fn new_codes(st: &AppState, account: Uuid, code: &str) -> ApiResult<Vec<String>> {
    prove(st, account, code).await?;
    replace_codes(st, account).await
}

/// Turn it off, against a current code or a recovery code.
pub async fn disable(st: &AppState, account: Uuid, code: &str, lang: Lang) -> ApiResult<()> {
    prove(st, account, code).await?;
    if store::remove(&st.pg, account).await? {
        tell(st, account, false, lang).await;
    }
    Ok(())
}

/// Whether the account is asked a second step.
pub(crate) async fn enabled(st: &AppState, account: Uuid) -> ApiResult<bool> {
    Ok(store::enabled(&st.pg, account).await?)
}

/// After a mailed code: the ticket of the second step, when the account asks for one.
pub async fn challenge(st: &AppState, account: Uuid) -> ApiResult<Option<String>> {
    if !store::enabled(&st.pg, account).await? {
        return Ok(None);
    }
    let ticket = new_token("2fa");
    store::put_ticket(
        &st.pg,
        hash_token(&ticket),
        account,
        WAITS_FOR.as_secs_f64(),
    )
    .await?;
    Ok(Some(ticket))
}

/// The second step of a sign-in: whose session to open.
pub async fn answer(st: &AppState, ip: &str, ticket: &str, code: &str) -> ApiResult<Uuid> {
    let limits = st.cfg.auth_limits;
    throttle::allow(st, &format!("second:ip:{ip}"), limits.verify_per_ip).await?;
    let hash = hash_token(ticket);
    let account = store::try_ticket(&st.pg, &hash, MOST_TRIES)
        .await?
        .ok_or_else(|| ApiError::bad("sign in again"))?;
    prove(st, account, code).await?;
    if !store::spend_ticket(&st.pg, &hash).await? {
        return Err(wrong());
    }
    Ok(account)
}

/// The operator's way back in for someone who lost both the app and the recovery codes.
pub async fn disable_for(st: &AppState, email: &str) -> anyhow::Result<bool> {
    let email = email.trim().to_lowercase();
    let Some(account) = store::account_of(&st.pg, &email).await? else {
        anyhow::bail!("no account has that address");
    };
    let removed = store::remove(&st.pg, account).await?;
    if removed {
        // Awaited: the command's process ends as soon as it returns.
        let message = mail::second_factor_message(&st.cfg.public_url, false, Lang::default());
        match st.mailer.send(&email, message).await {
            Ok(()) => mail_count::record(&st.pg, None, mail_count::Kind::Security).await,
            Err(e) => tracing::error!(error = %e, "a security mail could not be sent"),
        }
    }
    Ok(removed)
}

/// Seal every secret again under the newest vault key. Answers how many.
pub async fn reseal_all(pg: &PgPool, keys: &VaultKeys) -> anyhow::Result<usize> {
    let mut done = 0;
    for (account, version, nonce, sealed) in store::sealed_under_older(pg, keys.current()).await? {
        let before = sealed.clone();
        let old = Sealed {
            version,
            nonce,
            sealed,
        };
        let Some(secret) = vault::open_bytes(keys, account, SEALED_AS, &old) else {
            tracing::warn!(%account, "a second-factor secret does not open: left as is");
            continue;
        };
        let new = vault::seal_bytes(keys, account, SEALED_AS, secret)?;
        done += usize::from(store::reseal(pg, account, &before, new).await?);
    }
    Ok(done)
}

/// Delete the sign-ins nobody finished in time.
pub async fn prune(pg: &PgPool) -> sqlx::Result<()> {
    store::delete_expired(pg).await
}

async fn limit(st: &AppState, account: Uuid) -> ApiResult<()> {
    let limits = st.cfg.auth_limits;
    throttle::allow(st, &format!("second:{account}"), limits.verify_per_email).await?;
    throttle::allow_per(
        st,
        &format!("second-day:{account}"),
        limits.digit_guesses_per_day,
        DAY_SECS,
    )
    .await
}

fn normalize(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// A current code of the app, or an unused recovery code, within the limits. Spends it.
async fn prove(st: &AppState, account: Uuid, typed: &str) -> ApiResult<()> {
    let found = store::totp(&st.pg, account)
        .await?
        .filter(|t| t.confirmed)
        .ok_or_else(|| ApiError::bad("two-step verification is off"))?;
    limit(st, account).await?;
    let code = normalize(typed);
    let good = if code.len() == CODE_LEN {
        store::use_recovery(&st.pg, account, hash_recovery(account, &code)).await?
    } else {
        app_code(st, account, found, &code).await?
    };
    if good { Ok(()) } else { Err(wrong()) }
}

async fn app_code(st: &AppState, account: Uuid, found: store::Totp, code: &str) -> ApiResult<bool> {
    let sealed = Sealed {
        version: found.key_version,
        nonce: found.nonce,
        sealed: found.sealed,
    };
    let secret = vault::open_bytes(keys(st)?, account, SEALED_AS, &sealed)
        .ok_or_else(|| ApiError::internal("a second-factor secret does not open"))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(ApiError::internal)?;
    let Some(step) = totp::step_of(&secret, code, now.as_secs()) else {
        return Ok(false);
    };
    Ok(store::use_step(&st.pg, account, step).await?)
}

fn hash_recovery(account: Uuid, code: &str) -> Vec<u8> {
    hash_token(&format!("recovery:{account}:{code}"))
}

async fn replace_codes(st: &AppState, account: Uuid) -> ApiResult<Vec<String>> {
    let codes: Vec<String> = (0..CODES).map(|_| new_code()).collect();
    let hashes: Vec<Vec<u8>> = codes
        .iter()
        .map(|c| hash_recovery(account, &normalize(c)))
        .collect();
    store::confirm(&st.pg, account, &hashes).await?;
    Ok(codes)
}

/// `ABCDE-FGHJK`.
fn new_code() -> String {
    // Bytes 0 to 5 and 9 to 15 of a v4 uuid are all random.
    let id = Uuid::new_v4().into_bytes();
    let mut code: String = id[..6]
        .iter()
        .chain(&id[9..13])
        .map(|b| ALPHABET[usize::from(b & 31)] as char)
        .collect();
    code.insert(CODE_LEN / 2, '-');
    code
}

/// Mail the person that the second step was turned on or off. A failure is only logged.
async fn tell(st: &AppState, account: Uuid, on: bool, lang: Lang) {
    let to = match store::email(&st.pg, account).await {
        Ok(to) => to,
        Err(e) => {
            tracing::warn!(error = %e, "a security mail could not be addressed");
            return;
        }
    };
    let message = mail::second_factor_message(&st.cfg.public_url, on, lang);
    let (mailer, pg) = (st.mailer.clone(), st.pg.clone());
    tokio::spawn(async move {
        match mailer.send(&to, message).await {
            Ok(()) => mail_count::record(&pg, None, mail_count::Kind::Security).await,
            Err(e) => tracing::error!(error = %e, "a security mail could not be sent"),
        }
    });
}
