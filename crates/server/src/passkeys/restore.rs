//! Restore keys: a key the Android app makes by itself right after signing in, which the system
//! carries to the person's next phone so that the app signs in there without a gesture.
//!
//! Owns: their rules. They answer the named Android apps alone, never a browser; the device is not
//! asked who holds it; they are listed nowhere. One goes when its device signs out or is removed,
//! with the passkey it descends from, or after 180 days without use. Entry points: `ask_new`,
//! `register`, `ask_sign_in`, `sign_in`. Not allowed: routes.
use super::{ASKED_FOR, PROOF, Question, android_origin, ask, store};
use crate::{
    AppState,
    error::{ApiError, ApiResult},
    second_factor, signin,
};
use serde_json::Value as J;
use std::time::Duration;
use url::Url;
use uuid::Uuid;
use webauthn_rs_core::{WebauthnCore, proto::*};

/// `credentials.kind` of a restore key.
const KIND: &str = "restore";
const ADD: &str = "restore-add";
const SIGN_IN: &str = "restore-sign-in";
/// The most restore keys of one account: past it, the least recently used goes.
const MOST: i64 = 10;
/// How long one is kept without being used.
pub(super) const KEPT: Duration = Duration::from_secs(180 * 24 * 60 * 60);

/// The library, answering the Android apps this server names and nothing else.
fn library(st: &AppState) -> ApiResult<WebauthnCore> {
    let domain = Url::parse(&st.cfg.public_url)
        .map_err(ApiError::internal)?
        .domain()
        .map(str::to_string);
    let certificates = st.cfg.android_apps.iter().flat_map(|(_, prints)| prints);
    let origins: Vec<Url> = certificates.filter_map(|p| android_origin(p)).collect();
    let Some(domain) = domain.filter(|_| !origins.is_empty()) else {
        return Err(ApiError::bad("this server has no restore keys"));
    };
    Ok(WebauthnCore::new_unsafe_experts_only(
        "Tracklet",
        &domain,
        origins,
        ASKED_FOR,
        Some(false),
        Some(false),
    ))
}

fn refused() -> ApiError {
    ApiError::bad("that restore key did not work")
}

/// An installed app that signed in just now, by any means, may make a restore key.
async fn require_fresh_app(st: &AppState, session: Uuid) -> ApiResult<()> {
    if store::app_signed_in_within(&st.pg, session, PROOF.as_secs_f64()).await? {
        return Ok(());
    }
    Err(ApiError::forbidden(
        "a restore key is made by the app right after signing in",
    ))
}

pub async fn ask_new(st: &AppState, account: Uuid, session: Uuid) -> ApiResult<Question> {
    require_fresh_app(st, session).await?;
    let email = store::email(&st.pg, account).await?;
    let library = library(st)?;
    // The only policy under which a key may later answer without checking who holds it.
    let builder = library
        .new_challenge_register_builder(account.as_bytes(), &email, &email)
        .map_err(ApiError::internal)?
        .user_verification_policy(UserVerificationPolicy::Discouraged_DO_NOT_USE)
        .require_resident_key(true);
    let (options, state) = library
        .generate_challenge_register(builder)
        .map_err(ApiError::internal)?;
    ask(st, Some(account), ADD, &state, &options).await
}

/// Keep the key the app made, as the one of this session.
pub async fn register(
    st: &AppState,
    account: Uuid,
    session: Uuid,
    question: Uuid,
    answer: J,
) -> ApiResult<()> {
    require_fresh_app(st, session).await?;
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
    let key = store::NewKey {
        account,
        kind: KIND,
        credential_id: made.cred_id.as_ref(),
        data: serde_json::to_value(&made).map_err(ApiError::internal)?,
        name: "",
    };
    let id = store::insert_key(&st.pg, key).await?.ok_or_else(refused)?;
    store::take_over(&st.pg, account, session, id).await?;
    store::keep_latest(&st.pg, account, KIND, MOST).await?;
    Ok(())
}

pub async fn ask_sign_in(st: &AppState) -> ApiResult<Question> {
    let library = library(st)?;
    let builder = library
        .new_challenge_authenticate_builder(
            vec![],
            Some(UserVerificationPolicy::Discouraged_DO_NOT_USE),
        )
        .map_err(ApiError::internal)?
        .allow_backup_eligible_upgrade(true);
    let (options, state) = library
        .generate_challenge_authenticate(builder)
        .map_err(ApiError::internal)?;
    ask(st, None, SIGN_IN, &state, &options).await
}

/// Who signed `question`: their account, the restore key and the passkey it descends from.
pub async fn sign_in(
    st: &AppState,
    question: Uuid,
    answer: J,
) -> ApiResult<(Uuid, Uuid, Option<Uuid>)> {
    let (_, state) = store::take_challenge(&st.pg, question, SIGN_IN)
        .await?
        .ok_or_else(refused)?;
    let mut state: AuthenticationState =
        serde_json::from_value(state).map_err(ApiError::internal)?;
    let answer: PublicKeyCredential = serde_json::from_value(answer).map_err(|_| refused())?;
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
    // Nobody is asked to confirm a restore key, so it does not stand for the second step.
    if second_factor::enabled(st, account).await? {
        return Err(ApiError::forbidden(
            "this account asks for two steps: sign in again",
        ));
    }
    signin::proven(st, account).await?;
    Ok((account, key, store::origin(&st.pg, key).await?))
}
