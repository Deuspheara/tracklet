//! The end of Sign in with Slack: what Slack's answer links.
//!
//! Owns: checking the answer and saying how it went.
//! Not allowed: linking without the person's own one-time value.
use super::store;
use crate::error::*;
use crate::state::*;
use axum::response::{IntoResponse, Redirect, Response};
use connectors::slack::Slack;
use connectors::slack::identity::Person;
use std::collections::BTreeMap;
use uuid::Uuid;

const NOT_CONFIRMED: &str = "Slack did not confirm who you are";

fn back(st: &AppState, slug: &str, outcome: &str, say: &str) -> Response {
    let say: String = url::form_urlencoded::byte_serialize(say.as_bytes()).collect();
    Redirect::to(&format!(
        "{}/app/{slug}/settings/notifications?slack_{outcome}={say}",
        st.cfg.public_url
    ))
    .into_response()
}

/// What the person's one-time value was made for.
struct Began {
    ws: Uuid,
    nonce: String,
    connection: Uuid,
}

async fn claim(st: &AppState, account: Uuid, state: &str) -> ApiResult<Began> {
    let expired = || ApiError::bad("this link has expired or was used: link again");
    // Once, for the person it was made for, for a few minutes.
    let (ws, Some(nonce), Some(connection)) = store::claim(&st.pg, state, account)
        .await?
        .ok_or_else(expired)?
    else {
        return Err(expired());
    };
    Ok(Began {
        ws,
        nonce,
        connection,
    })
}

/// Who signed in, or what to tell the person.
async fn who(
    st: &AppState,
    slack: &Slack,
    began: &Began,
    query: &BTreeMap<String, String>,
) -> ApiResult<Result<Person, &'static str>> {
    if query.contains_key("error") {
        return Ok(Err(NOT_CONFIRMED));
    }
    let Some(team) = store::team_of(&st.pg, began.connection, began.ws).await? else {
        return Ok(Err("Slack is no longer connected"));
    };
    let code = query.get("code").map(String::as_str).unwrap_or_default();
    let who = match slack.identify(code, &began.nonce).await {
        Ok(who) => who,
        Err(e) => {
            tracing::warn!(ws = %began.ws, error = %e, "Slack sign-in refused");
            return Ok(Err(NOT_CONFIRMED));
        }
    };
    if who.team != team {
        return Ok(Err(
            "that Slack account is in another Slack workspace than the one connected",
        ));
    }
    Ok(Ok(who))
}

/// Link `account` from what Slack sent the browser back with.
pub(super) async fn finish(
    st: &AppState,
    account: Uuid,
    query: &BTreeMap<String, String>,
) -> ApiResult<Response> {
    let slack = st
        .integrations
        .slack
        .clone()
        .ok_or_else(|| ApiError::not_found("this server has no Slack app"))?;
    let state = query.get("state").map(String::as_str).unwrap_or_default();
    let began = claim(st, account, state).await?;
    let (ws, connection) = (began.ws, began.connection);
    let slug = store::slug_of(&st.pg, ws)
        .await?
        .ok_or_else(|| ApiError::not_found("no such workspace"))?;
    if !store::member(st, ws, account).await? {
        return Err(ApiError::forbidden("you are no longer in this workspace"));
    }
    let who = match who(st, &slack, &began, query).await? {
        Ok(who) => who,
        Err(problem) => return Ok(back(st, &slug, "problem", problem)),
    };
    let now = st.engine.clock.now_ms();
    store::relink(&st.pg, connection, ws, account, &who, now).await?;
    tracing::info!(%ws, %account, %connection, "Slack account linked");
    Ok(back(st, &slug, "linked", &who.name))
}
