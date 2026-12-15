//! The stand-in's REST API.
//!
//! Owns: `router`.
use super::{CLIENT_ID, CLIENT_SECRET, Shared, State as Fake};
use aws_lc_rs::signature::{RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};
use axum::extract::{Form, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

type Params = Query<HashMap<String, String>>;
type Answer = Result<Response, StatusCode>;

pub(super) fn router(shared: Shared) -> Router {
    Router::new()
        .route("/login/oauth/access_token", post(sign_in))
        .route("/user/installations", get(person_installations))
        .route(
            "/app/installations/{id}",
            get(installation).delete(uninstall),
        )
        .route("/app/installations/{id}/access_tokens", post(token))
        .route("/installation/repositories", get(repositories))
        .route("/repos/{owner}/{name}/pulls", get(pulls))
        .route("/repos/{owner}/{name}/pulls/{number}", get(pull))
        .route(
            "/repos/{owner}/{name}/issues/{number}/comments",
            get(comments).post(comment),
        )
        .layer(middleware::from_fn_with_state(shared.clone(), weather))
        .with_state(shared)
}

/// Record the request, and misbehave when asked to.
async fn weather(State(s): State<Shared>, request: Request, next: Next) -> Response {
    let (limited, failing) = {
        let mut state = s.state.lock();
        let line = format!("{} {}", request.method(), request.uri().path());
        state.calls.push(line);
        let limited = (state.limited.0 > 0).then(|| {
            state.limited.0 -= 1;
            state.limited.1
        });
        let failing = limited.is_none() && state.failing > 0;
        if failing {
            state.failing -= 1;
        }
        (limited, failing)
    };
    if let Some(seconds) = limited {
        let wait = [("retry-after", seconds.to_string())];
        return (StatusCode::TOO_MANY_REQUESTS, wait).into_response();
    }
    if failing {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    next.run(request).await
}

fn bearer(headers: &HeaderMap) -> Result<&str, StatusCode> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)
}

/// The app itself: a token signed with its key that has not expired.
fn app(s: &Shared, headers: &HeaderMap) -> Result<(), StatusCode> {
    let token = bearer(headers)?;
    let refused = StatusCode::UNAUTHORIZED;
    let (message, signature) = token.rsplit_once('.').ok_or(refused)?;
    let signature = URL_SAFE_NO_PAD.decode(signature).map_err(|_| refused)?;
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, s.public_key.as_slice())
        .verify(message.as_bytes(), &signature)
        .map_err(|_| refused)?;
    let claims = message.split_once('.').ok_or(refused)?.1;
    let claims = URL_SAFE_NO_PAD.decode(claims).map_err(|_| refused)?;
    let claims: Value = serde_json::from_slice(&claims).map_err(|_| refused)?;
    let now = super::time::now();
    let fresh = claims["exp"]
        .as_u64()
        .is_some_and(|e| e > now && e <= now + 600);
    (fresh && claims["iss"] == "1234")
        .then_some(())
        .ok_or(refused)
}

fn of_installation(state: &Fake, headers: &HeaderMap) -> Result<u64, StatusCode> {
    let token = bearer(headers)?;
    state
        .tokens
        .get(token)
        .copied()
        .ok_or(StatusCode::UNAUTHORIZED)
}

async fn sign_in(State(s): State<Shared>, Form(form): Form<HashMap<String, String>>) -> Answer {
    let mut state = s.state.lock();
    let ours = form.get("client_id").is_some_and(|v| v == CLIENT_ID)
        && form
            .get("client_secret")
            .is_some_and(|v| v == CLIENT_SECRET);
    // GitHub answers 200 with an error for a code it does not take.
    let person = form.get("code").and_then(|c| state.codes.remove(c));
    Ok(Json(match person.filter(|_| ours) {
        Some(person) => json!({ "access_token": format!("person-{person}") }),
        None => json!({ "error": "bad_verification_code" }),
    })
    .into_response())
}

async fn person_installations(State(s): State<Shared>, headers: HeaderMap) -> Answer {
    let person = bearer(&headers)?
        .strip_prefix("person-")
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let state = s.state.lock();
    let ids: Vec<Value> = state
        .people
        .get(person)
        .into_iter()
        .flatten()
        .filter(|id| state.installations.contains_key(id))
        .map(|id| json!({ "id": id }))
        .collect();
    Ok(Json(json!({ "installations": ids })).into_response())
}

async fn installation(State(s): State<Shared>, Path(id): Path<u64>, headers: HeaderMap) -> Answer {
    app(&s, &headers)?;
    let state = s.state.lock();
    let found = state.installations.get(&id).ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(json!({
        "id": id,
        "account": { "login": found.account },
        "suspended_at": found.suspended.then_some("2026-01-01T00:00:00Z"),
    }))
    .into_response())
}

async fn uninstall(State(s): State<Shared>, Path(id): Path<u64>, headers: HeaderMap) -> Answer {
    app(&s, &headers)?;
    let mut state = s.state.lock();
    state
        .installations
        .remove(&id)
        .ok_or(StatusCode::NOT_FOUND)?;
    state.tokens.retain(|_, of| *of != id);
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn token(State(s): State<Shared>, Path(id): Path<u64>, headers: HeaderMap) -> Answer {
    app(&s, &headers)?;
    let mut state = s.state.lock();
    let found = state.installations.get(&id).ok_or(StatusCode::NOT_FOUND)?;
    if found.suspended {
        return Err(StatusCode::FORBIDDEN);
    }
    state.next += 1;
    let token = format!("installation-{id}-{}", state.next);
    state.tokens.insert(token.clone(), id);
    Ok((StatusCode::CREATED, Json(json!({ "token": token }))).into_response())
}

async fn repositories(State(s): State<Shared>, headers: HeaderMap, Query(q): Params) -> Answer {
    let state = s.state.lock();
    let id = of_installation(&state, &headers)?;
    let found = state.installations.get(&id).ok_or(StatusCode::NOT_FOUND)?;
    let names: Vec<Value> = page(&q, found.repos.keys())
        .map(|r| json!({ "full_name": r }))
        .collect();
    Ok(Json(json!({ "repositories": names })).into_response())
}

fn page<T>(q: &HashMap<String, String>, all: impl Iterator<Item = T>) -> impl Iterator<Item = T> {
    let number = |name: &str, other| q.get(name).and_then(|v| v.parse().ok()).unwrap_or(other);
    let (size, at): (usize, usize) = (number("per_page", 30), number("page", 1));
    all.skip(size * at.saturating_sub(1)).take(size)
}

async fn pulls(
    State(s): State<Shared>,
    Path((owner, name)): Path<(String, String)>,
    headers: HeaderMap,
    Query(q): Params,
) -> Answer {
    let state = s.state.lock();
    let id = of_installation(&state, &headers)?;
    let repo = format!("{owner}/{name}");
    if state.blocked.contains(&repo) {
        return Err(StatusCode::FORBIDDEN);
    }
    let found = state
        .installations
        .get(&id)
        .and_then(|i| i.repos.get(&repo))
        .ok_or(StatusCode::NOT_FOUND)?;
    let open_only = q.get("state").is_some_and(|v| v == "open");
    let mut list: Vec<_> = found
        .values()
        .filter(|p| !open_only || !(p.closed || p.merged))
        .collect();
    list.sort_by_key(|p| std::cmp::Reverse((p.updated, p.number)));
    let items: Vec<Value> = page(&q, list.into_iter()).map(|p| p.json(&repo)).collect();
    let body = Value::Array(items).to_string();
    let hash = Sha256::digest(body.as_bytes());
    let tag = format!(
        "\"{}\"",
        hash.iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|v| v.as_bytes() == tag.as_bytes())
    {
        return Ok((StatusCode::NOT_MODIFIED, [(header::ETAG, tag)]).into_response());
    }
    let kind = [
        (header::CONTENT_TYPE, "application/json".to_string()),
        (header::ETAG, tag),
    ];
    Ok((kind, body).into_response())
}

async fn pull(
    State(s): State<Shared>,
    Path((owner, name, number)): Path<(String, String, i64)>,
    headers: HeaderMap,
) -> Answer {
    let state = s.state.lock();
    let id = of_installation(&state, &headers)?;
    let repo = format!("{owner}/{name}");
    let found = state
        .installations
        .get(&id)
        .and_then(|i| i.repos.get(&repo))
        .and_then(|p| p.get(&number))
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(found.json(&repo)).into_response())
}

async fn comments(
    State(s): State<Shared>,
    Path((owner, name, number)): Path<(String, String, i64)>,
    headers: HeaderMap,
    Query(q): Params,
) -> Answer {
    let state = s.state.lock();
    of_installation(&state, &headers)?;
    let key = (format!("{owner}/{name}"), number);
    let list: Vec<Value> = page(&q, state.comments.get(&key).into_iter().flatten())
        .map(|(id, body)| comment_json(&key, *id, body))
        .collect();
    Ok(Json(list).into_response())
}

fn comment_json((repo, number): &(String, i64), id: u64, body: &str) -> Value {
    json!({
        "id": id,
        "body": body,
        "html_url": format!("https://github.com/{repo}/pull/{number}#issuecomment-{id}"),
    })
}

async fn comment(
    State(s): State<Shared>,
    Path((owner, name, number)): Path<(String, String, i64)>,
    headers: HeaderMap,
    Json(sent): Json<Value>,
) -> Answer {
    let mut state = s.state.lock();
    let installation = of_installation(&state, &headers)?;
    let repo = format!("{owner}/{name}");
    let known = state
        .installations
        .get(&installation)
        .is_some_and(|i| i.repos.contains_key(&repo));
    if !known {
        return Err(StatusCode::NOT_FOUND);
    }
    let body = sent["body"]
        .as_str()
        .ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
    state.next += 1;
    let id = state.next;
    let key = (repo, number);
    state
        .comments
        .entry(key.clone())
        .or_default()
        .push((id, body.to_string()));
    if std::mem::take(&mut state.drop_next_comment) {
        return Err(StatusCode::BAD_GATEWAY);
    }
    Ok((StatusCode::CREATED, Json(comment_json(&key, id, body))).into_response())
}
