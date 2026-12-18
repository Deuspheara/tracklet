//! An optional password. A mailed code always signs in too, so a forgotten or guessed-at password
//! never shuts a person out: they sign in by mail and set another one.
//!
//! Only an argon2id hash is kept. Setting and removing need a recent sign-in by mail or passkey: a
//! session opened by a password does not count, so a stolen password cannot replace itself. Tries
//! are limited per address, per day and per IP address, and two-step verification is still asked.
//! Owns: `is_set`, `set`, `remove`, `check`. Depends on: `throttle`, `passkeys` (whether the
//! session signed in just now), `mail` (telling the person). Not allowed: routes.
mod leaked;
mod store;

use crate::{
    AppState,
    error::{ApiError, ApiResult},
    i18n::Lang,
    mail, mail_count, passkeys, throttle,
};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use std::sync::LazyLock;
use tokio::sync::Semaphore;
use uuid::Uuid;

const SHORTEST: usize = 12;
const LONGEST: usize = 128;
const DAY_SECS: u32 = 24 * 60 * 60;

/// Each hash takes 19 MiB and a core for a moment: a few at a time, the rest wait.
static HASHING: Semaphore = Semaphore::const_new(4);
/// What an unknown address is checked against, so that it takes as long as a known one.
static NOBODY: LazyLock<String> =
    LazyLock::new(|| hash_now("no account has this").unwrap_or_default());

fn hash_now(password: &str) -> Option<String> {
    let hash = Argon2::default().hash_password(password.as_bytes()).ok()?;
    Some(hash.to_string())
}

/// Run argon2 off the async threads.
async fn slowly<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> ApiResult<T> {
    let _turn = HASHING.acquire().await.map_err(ApiError::internal)?;
    tokio::task::spawn_blocking(work)
        .await
        .map_err(ApiError::internal)
}

/// Why `password` cannot be the one of `email`, if it cannot.
fn refused(password: &str, email: &str) -> Option<&'static str> {
    let length = password.chars().count();
    if length < SHORTEST {
        return Some("use at least 12 characters");
    }
    if length > LONGEST {
        return Some("use at most 128 characters");
    }
    let lower = password.to_lowercase();
    let name = email.split('@').next().unwrap_or_default();
    if name.len() >= 4 && lower.contains(name) {
        return Some("do not put your email address in your password");
    }
    let mut seen: Vec<char> = lower.chars().collect();
    seen.sort_unstable();
    seen.dedup();
    if seen.len() < 5 || leaked::contains(password) {
        return Some("this password is too easy to guess");
    }
    None
}

async fn require_recent_sign_in(st: &AppState, session: Uuid) -> ApiResult<()> {
    if passkeys::may_add(st, session).await? {
        return Ok(());
    }
    Err(ApiError::forbidden(
        "sign in again with an email code to change your password",
    ))
}

pub async fn is_set(st: &AppState, account: Uuid) -> ApiResult<bool> {
    Ok(store::is_set(&st.pg, account).await?)
}

/// Set or replace the password of a signed-in person.
pub async fn set(
    st: &AppState,
    account: Uuid,
    session: Uuid,
    password: String,
    lang: Lang,
) -> ApiResult<()> {
    require_recent_sign_in(st, session).await?;
    let most = st.cfg.auth_limits.verify_per_email;
    throttle::allow(st, &format!("password-set:{account}"), most).await?;
    let email = store::email(&st.pg, account).await?;
    if let Some(why) = refused(&password, &email) {
        return Err(ApiError::bad(why));
    }
    let hash = slowly(move || hash_now(&password))
        .await?
        .ok_or_else(|| ApiError::internal("a password could not be hashed"))?;
    store::put(&st.pg, account, session, &hash).await?;
    tell(st, email, true, lang);
    Ok(())
}

pub async fn remove(st: &AppState, account: Uuid, session: Uuid, lang: Lang) -> ApiResult<()> {
    require_recent_sign_in(st, session).await?;
    if store::remove(&st.pg, account, session).await? {
        tell(st, store::email(&st.pg, account).await?, false, lang);
    }
    Ok(())
}

/// Whose account `email` and `password` open, within the limits. The same answer for a wrong
/// password, an address without one and an address nobody has.
pub async fn check(st: &AppState, ip: &str, email: &str, password: String) -> ApiResult<Uuid> {
    let limits = st.cfg.auth_limits;
    throttle::allow(st, &format!("password:ip:{ip}"), limits.verify_per_ip).await?;
    let email = email.trim().to_lowercase();
    throttle::allow(st, &format!("password:{email}"), limits.verify_per_email).await?;
    throttle::allow_per(
        st,
        &format!("password-day:{email}"),
        limits.digit_guesses_per_day,
        DAY_SECS,
    )
    .await?;
    let wrong = || ApiError::bad("wrong email address or password");
    if password.chars().count() > LONGEST {
        return Err(wrong());
    }
    let found = store::by_email(&st.pg, &email).await?;
    let known = found.as_ref().map(|(_, hash)| hash.clone());
    let right = slowly(move || {
        let hash = known.as_deref().unwrap_or(&NOBODY);
        Argon2::default()
            .verify_password(password.as_bytes(), hash)
            .is_ok()
    })
    .await?;
    match found {
        Some((account, _)) if right => Ok(account),
        _ => Err(wrong()),
    }
}

/// Mail the person that the password was set or removed. A failure is only logged.
fn tell(st: &AppState, to: String, set: bool, lang: Lang) {
    let message = mail::password_message(&st.cfg.public_url, set, lang);
    let (mailer, pg) = (st.mailer.clone(), st.pg.clone());
    tokio::spawn(async move {
        match mailer.send(&to, message).await {
            Ok(()) => mail_count::record(&pg, None, mail_count::Kind::Security).await,
            Err(e) => tracing::error!(error = %e, "a security mail could not be sent"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::refused;

    #[test]
    fn refuses_weak_ones() {
        let email = "marie@example.com";
        for weak in [
            "short",
            "123456789012",
            "aaaaaaaaaaaaaaaa",
            "Marie-is-here-2026",
        ] {
            assert!(refused(weak, email).is_some(), "{weak}");
        }
        assert_eq!(refused("a quiet heron at 5 past noon", email), None);
    }
}
