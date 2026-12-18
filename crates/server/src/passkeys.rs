//! Passkeys (WebAuthn): a key pair held by the person's device, of which the server keeps the
//! public half. Signing in is the device signing a question the server has just asked.
//!
//! Owns: the rules of registering, signing in with, naming and removing a passkey. Every question
//! is stored, answered once and within minutes; the device must have checked who holds it
//! (fingerprint, face or screen lock); it answers only this server's address or the Android app
//! signed with one of the named certificates. Entry points: `ask_new`, `register`, `ask_sign_in`,
//! `sign_in`, `list`, `rename`, `remove`, `prune`, and `restore`
//! for the keys that bring an Android app back. Depends on: `mail` (telling the person).
//! Not allowed: routes.
pub mod restore;
mod store;

use crate::{
    AppState,
    error::{ApiError, ApiResult},
    i18n::Lang,
    mail, mail_count, signin,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::Value as J;
use sqlx::PgPool;
use std::time::Duration;
use url::Url;
use uuid::Uuid;
use webauthn_rs_core::{WebauthnCore, proto::*};

/// `credentials.kind` of a passkey.
const KIND: &str = "passkey";
const ADD: &str = "passkey-add";
const SIGN_IN: &str = "passkey-sign-in";
/// How long a question stays answerable.
const ASKED_FOR: Duration = Duration::from_secs(5 * 60);
/// How long after signing in passkeys can be changed without signing in again.
const PROOF: Duration = Duration::from_secs(10 * 60);
/// The most passkeys of one account.
const MOST: usize = 20;
const NAME_MAX: usize = 80;

pub struct Passkey {
    pub id: Uuid,
    pub name: String,
    /// In milliseconds.
    pub created_at: i64,
    pub used_at: Option<i64>,
}

/// A question for a device: its id, to send back with the answer, and the WebAuthn options.
pub struct Question {
    pub id: Uuid,
    pub options: J,
}

/// Whether this server can have passkeys: it needs a name for an address, not a number.
pub fn available(public_url: &str) -> bool {
    Url::parse(public_url).is_ok_and(|url| url.domain().is_some())
}

/// The library, set up for this server's address and the Android apps it names.
fn library(st: &AppState) -> ApiResult<WebauthnCore> {
    let public = Url::parse(&st.cfg.public_url).map_err(ApiError::internal)?;
    let domain = public
        .domain()
        .ok_or_else(|| ApiError::bad("this server has no passkeys"))?
        .to_string();
    // A development web app runs on a port of its own.
    let any_port = domain == "localhost";
    let mut origins = vec![public];
    let certificates = st.cfg.android_apps.iter().flat_map(|(_, prints)| prints);
    origins.extend(certificates.filter_map(|print| android_origin(print)));
    Ok(WebauthnCore::new_unsafe_experts_only(
        "Tracklet",
        &domain,
        origins,
        ASKED_FOR,
        Some(false),
        Some(any_port),
    ))
}

/// What an Android app signed with this certificate (`AA:BB:…`, its SHA-256) says it is.
fn android_origin(fingerprint: &str) -> Option<Url> {
    let bytes: Vec<u8> = fingerprint
        .split(':')
        .map(|pair| u8::from_str_radix(pair, 16).ok())
        .collect::<Option<_>>()?;
    let hash = (bytes.len() == 32).then(|| URL_SAFE_NO_PAD.encode(bytes))?;
    Url::parse(&format!("android:apk-key-hash:{hash}")).ok()
}

fn refused() -> ApiError {
    ApiError::bad("that passkey did not work")
}

/// Whether the session may change the passkeys now, or has to sign in again first.
pub async fn may_add(st: &AppState, session: Uuid) -> ApiResult<bool> {
    Ok(store::proved_within(&st.pg, session, PROOF.as_secs_f64()).await?)
}

async fn require_proof(st: &AppState, session: Uuid) -> ApiResult<()> {
    if may_add(st, session).await? {
        return Ok(());
    }
    Err(ApiError::forbidden("sign in again to change your passkeys"))
}

fn records(rows: Vec<J>) -> ApiResult<Vec<Credential>> {
    rows.into_iter()
        .map(|row| serde_json::from_value(row).map_err(ApiError::internal))
        .collect()
}

/// Ask the device of a signed-in person for a new passkey.
pub async fn ask_new(st: &AppState, account: Uuid, session: Uuid) -> ApiResult<Question> {
    require_proof(st, session).await?;
    let have = records(store::records(&st.pg, account, KIND).await?)?;
    if have.len() >= MOST {
        return Err(ApiError::bad("remove a passkey before adding one"));
    }
    let email = store::email(&st.pg, account).await?;
    let library = library(st)?;
    let builder = library
        .new_challenge_register_builder(account.as_bytes(), &email, &email)
        .map_err(ApiError::internal)?
        .user_verification_policy(UserVerificationPolicy::Required)
        .require_resident_key(true)
        .exclude_credentials(Some(have.into_iter().map(|c| c.cred_id).collect()));
    let (options, state) = library
        .generate_challenge_register(builder)
        .map_err(ApiError::internal)?;
    ask(st, Some(account), ADD, &state, &options).await
}

async fn ask(
    st: &AppState,
    account: Option<Uuid>,
    purpose: &str,
    state: &impl serde::Serialize,
    options: &impl serde::Serialize,
) -> ApiResult<Question> {
    let state = serde_json::to_value(state).map_err(ApiError::internal)?;
    let id = store::put_challenge(&st.pg, account, purpose, state, ASKED_FOR.as_secs_f64()).await?;
    let options = serde_json::to_value(options).map_err(ApiError::internal)?;
    Ok(Question { id, options })
}

/// Keep the passkey a device made in answer to `question`.
pub async fn register(
    st: &AppState,
    account: Uuid,
    session: Uuid,
    question: Uuid,
    answer: J,
    name: &str,
    lang: Lang,
) -> ApiResult<Passkey> {
    require_proof(st, session).await?;
    let (asked, state) = store::take_challenge(&st.pg, question, ADD)
        .await?
        .ok_or_else(refused)?;
    if asked != Some(account) {
        return Err(refused());
    }
    let state: RegistrationState = serde_json::from_value(state).map_err(ApiError::internal)?;
    let answer: RegisterPublicKeyCredential =
        serde_json::from_value(answer).map_err(|_| refused())?;
    let made = library(st)?
        .register_credential(&answer, &state, None)
        .map_err(|_| refused())?;
    let name = clean_name(name).unwrap_or_else(|| "Passkey".into());
    let key = store::NewKey {
        account,
        kind: KIND,
        credential_id: made.cred_id.as_ref(),
        data: serde_json::to_value(&made).map_err(ApiError::internal)?,
        name: &name,
    };
    let id = store::insert_key(&st.pg, key).await?.ok_or_else(refused)?;
    tell(st, account, Change::Added, &name, lang).await;
    list(st, account)
        .await?
        .into_iter()
        .find(|k| k.id == id)
        .ok_or_else(|| ApiError::not_found("no such passkey"))
}

/// Ask whoever is at the sign-in screen for one of their passkeys.
pub async fn ask_sign_in(st: &AppState) -> ApiResult<Question> {
    let library = library(st)?;
    let builder = library
        .new_challenge_authenticate_builder(vec![], Some(UserVerificationPolicy::Required))
        .map_err(ApiError::internal)?
        .allow_backup_eligible_upgrade(true);
    let (options, state) = library
        .generate_challenge_authenticate(builder)
        .map_err(ApiError::internal)?;
    ask(st, None, SIGN_IN, &state, &options).await
}

/// Who signed `question`: their account and the passkey they used.
pub async fn sign_in(st: &AppState, question: Uuid, answer: J) -> ApiResult<(Uuid, Uuid)> {
    let (_, state) = store::take_challenge(&st.pg, question, SIGN_IN)
        .await?
        .ok_or_else(refused)?;
    let mut state: AuthenticationState =
        serde_json::from_value(state).map_err(ApiError::internal)?;
    let answer: PublicKeyCredential = serde_json::from_value(answer).map_err(|_| refused())?;
    // The device names the account; its key then has to be one of that account's.
    let account = answer
        .response
        .user_handle
        .as_ref()
        .and_then(|handle| Uuid::from_slice(handle.as_ref()).ok())
        .ok_or_else(refused)?;
    let (key, data) = store::find(&st.pg, account, KIND, answer.raw_id.as_ref())
        .await?
        .ok_or_else(refused)?;
    let mut record: Credential = serde_json::from_value(data).map_err(ApiError::internal)?;
    state.set_allowed_credentials(vec![record.clone()]);
    let result = library(st)?
        .authenticate_credential(&answer, &state)
        .map_err(|_| refused())?;
    record.counter = record.counter.max(result.counter());
    record.backup_state = result.backup_state();
    record.backup_eligible |= result.backup_eligible();
    let data = serde_json::to_value(&record).map_err(ApiError::internal)?;
    store::used(&st.pg, key, data).await?;
    signin::proven(st, account).await?;
    Ok((account, key))
}

pub async fn list(st: &AppState, account: Uuid) -> ApiResult<Vec<Passkey>> {
    let keys = store::keys(&st.pg, account, KIND).await?;
    Ok(keys
        .into_iter()
        .map(|k| Passkey {
            id: k.id,
            name: k.name,
            created_at: k.created_at,
            used_at: k.used_at,
        })
        .collect())
}

fn clean_name(name: &str) -> Option<String> {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

pub async fn rename(
    st: &AppState,
    account: Uuid,
    session: Uuid,
    key: Uuid,
    name: &str,
) -> ApiResult<()> {
    require_proof(st, session).await?;
    let name = clean_name(name).ok_or_else(|| ApiError::bad("a passkey needs a name"))?;
    if !store::rename(&st.pg, account, key, &name).await? {
        return Err(ApiError::not_found("no such passkey"));
    }
    Ok(())
}

/// Remove a passkey and end the sessions it opened.
pub async fn remove(
    st: &AppState,
    account: Uuid,
    session: Uuid,
    key: Uuid,
    lang: Lang,
) -> ApiResult<()> {
    require_proof(st, session).await?;
    let name = list(st, account)
        .await?
        .into_iter()
        .find(|k| k.id == key)
        .ok_or_else(|| ApiError::not_found("no such passkey"))?
        .name;
    // Ended one by one, so that what they hold open closes; deleting the key takes any left.
    for session in store::sessions_of(&st.pg, key).await? {
        signin::end_session_of(st, account, session).await?;
    }
    if !store::delete(&st.pg, account, key).await? {
        return Err(ApiError::not_found("no such passkey"));
    }
    tell(st, account, Change::Removed, &name, lang).await;
    Ok(())
}

#[derive(Clone, Copy)]
enum Change {
    Added,
    Removed,
}

/// Mail the person that a way into their account was added or removed. It goes out on its own
/// and a failure is only logged: what was asked is already done.
async fn tell(st: &AppState, account: Uuid, change: Change, name: &str, lang: Lang) {
    let to = match store::email(&st.pg, account).await {
        Ok(to) => to,
        Err(e) => {
            tracing::warn!(error = %e, "a passkey mail could not be addressed");
            return;
        }
    };
    let added = matches!(change, Change::Added);
    let message = mail::passkey_message(&st.cfg.public_url, added, name, lang);
    let (mailer, pg) = (st.mailer.clone(), st.pg.clone());
    tokio::spawn(async move {
        match mailer.send(&to, message).await {
            Ok(()) => mail_count::record(&pg, None, mail_count::Kind::Security).await,
            Err(e) => tracing::error!(error = %e, "a passkey mail could not be sent"),
        }
    });
}

/// Delete the questions nobody answered in time and the restore keys long unused.
pub async fn prune(pg: &PgPool) -> sqlx::Result<()> {
    store::delete_expired(pg, restore::KEPT.as_secs_f64()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_android_certificate_gives_the_origin_its_app_names() {
        let print = vec!["ff"; 32].join(":");
        assert_eq!(
            android_origin(&print).unwrap().as_str(),
            "android:apk-key-hash:__________________________________________8"
        );
        assert!(android_origin("aa:bb").is_none());
        assert!(android_origin("not hex").is_none());
    }

    #[test]
    fn passkeys_need_a_named_server() {
        assert!(available("https://tracklet.example"));
        assert!(available("http://localhost:8080"));
        assert!(!available("http://10.0.0.4:8080"));
    }
}
