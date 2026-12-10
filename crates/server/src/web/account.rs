//! Deleting my account, from the browser and the phone apps (TRK-172): what would go and what
//! stays, a code mailed to the account's address, and the deletion itself.
//!
//! Only a signed-in session of a person may do it (no key, agent or connected app), and only
//! with a fresh code of its own purpose (`signin::request_erase_code`). What they wrote stays
//! under `erase::DELETED_NAME`. A workspace they own alone with others in it needs another owner
//! first; one they are the only member of is deleted with them, ticked by them
//! (`erase_workspace`, TRK-195). A workspace deletion that stopped part way blocks the account's
//! with a 500, and the next attempt finishes it first.
//! The store reviewers' account may be deleted too: it is set up again at once, empty
//! (`review::provision`), for the next review.
//! Owns: the `/api/web/account/deletion*` routes. Depends on: `erase`, `erase_workspace`,
//! `signin`, `review`.
use super::common::{Done, ErrorBody};
use super::session::{WebAuth, WithCookie, set_cookie};
use crate::throttle::ClientIp;
use crate::{erase, error::*, i18n::Lang, signin, state::*};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(preview, delete_account))
        .routes(routes!(request_code))
}

/// What deleting the account does to one workspace.
#[derive(Serialize, ToSchema, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// They leave it; what they wrote stays there.
    Leave,
    /// They are its only owner and others are in it: one of them must be made owner first.
    HandoverNeeded,
    /// They are its only member: it is deleted with them, once they tick it.
    DeletedWithYou,
}

#[derive(Serialize, ToSchema)]
pub struct WorkspaceOutcome {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub outcome: Outcome,
    /// The other people in it (agents do not count).
    pub other_members: i64,
    /// Their own rows there that go: notifications, favorites, drafts, private views...
    pub personal_rows: usize,
}

/// What goes beside the workspaces' rows.
#[derive(Serialize, ToSchema)]
pub struct Goes {
    /// Signed-in browsers and apps, this one included.
    pub sessions: i64,
    /// Phones registered for push.
    pub devices: i64,
    /// Personal API keys.
    pub api_keys: i64,
    /// Apps connected over OAuth.
    pub connected_apps: i64,
}

#[derive(Serialize, ToSchema)]
pub struct DeletionPreview {
    pub email: String,
    pub workspaces: Vec<WorkspaceOutcome>,
    pub goes: Goes,
    /// The name what they wrote is shown under afterwards.
    pub deleted_name: String,
    /// Whether a workspace can go with its only member: always, since TRK-195. Older servers
    /// said `false` and refused such an account with `workspace_deletion_unsupported`.
    pub workspace_deletion_supported: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct DeleteRequest {
    /// The code mailed by `requestAccountDeletionCode`.
    pub code: String,
    /// Exactly the workspaces the preview says go with the account (`deleted_with_you`).
    #[serde(default)]
    pub delete_workspaces: Vec<Uuid>,
}

/// Why a deletion was refused, and what holds now.
#[derive(Serialize, ToSchema, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// A workspace needs another owner first.
    HandoverNeeded,
    /// The workspaces ticked are not those that would go: things changed since the preview.
    PreviewChanged,
    /// A workspace would go with the account, which older servers could not do. Not sent since
    /// TRK-195; kept for the apps that know it.
    #[allow(dead_code)]
    WorkspaceDeletionUnsupported,
    /// Another deletion of the account is running.
    InProgress,
}

#[derive(Serialize, ToSchema)]
pub struct DeletionRefused {
    pub error: String,
    pub reason: Refusal,
    /// What deleting would do now.
    pub preview: DeletionPreview,
}

/// Why the code was refused.
#[derive(Serialize, ToSchema, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum CodeRefusal {
    /// Wrong, expired, already used, replaced by a newer code, or past its guesses.
    BadCode,
}

#[derive(Serialize, ToSchema)]
pub struct CodeRefused {
    pub error: String,
    pub reason: CodeRefusal,
}

fn outcome(space: &erase::Space) -> Outcome {
    if space.alone() {
        Outcome::DeletedWithYou
    } else if space.only_owner {
        Outcome::HandoverNeeded
    } else {
        Outcome::Leave
    }
}

/// The person's plan, refusing who is not a person.
async fn plan_of(st: &AppState, a: &crate::state::Authed) -> ApiResult<erase::Plan> {
    let kind = || async {
        sqlx::query_scalar!("SELECT kind FROM accounts WHERE id = $1", a.account_id)
            .fetch_optional(&st.pg)
            .await
    };
    let human: Option<i16> = kind().await?;
    match human {
        // Deleted since the session was checked: signed out, as the next request will be.
        None => return Err(ApiError::unauthorized()),
        Some(0) => {}
        Some(_) => {
            return Err(ApiError::forbidden(
                "only a person's account can be deleted",
            ));
        }
    }
    match erase::plan(st, a.account_id).await {
        Ok(plan) => Ok(plan),
        // Erased by another request between the two reads: signed out too.
        Err(_) if kind().await?.is_none() => Err(ApiError::unauthorized()),
        Err(e) => Err(ApiError::internal(e)),
    }
}

async fn describe(st: &AppState, plan: &erase::Plan) -> ApiResult<DeletionPreview> {
    let account = plan.account;
    let counts = sqlx::query!(
        r#"SELECT
             (SELECT count(*) FROM api_tokens WHERE account_id = $1 AND kind = 'session') AS "sessions!",
             (SELECT count(*) FROM push_devices WHERE account_id = $1) AS "devices!",
             (SELECT count(*) FROM api_tokens WHERE account_id = $1 AND kind = 'personal') AS "api_keys!",
             (SELECT count(*) FROM oauth_grants WHERE account_id = $1) AS "connected_apps!""#,
        account
    )
    .fetch_one(&st.pg)
    .await?;
    Ok(DeletionPreview {
        email: plan.email.clone(),
        workspaces: plan
            .spaces
            .iter()
            .map(|s| WorkspaceOutcome {
                id: s.id,
                slug: s.slug.clone(),
                name: s.name.clone(),
                outcome: outcome(s),
                other_members: s.others,
                personal_rows: s.personal,
            })
            .collect(),
        goes: Goes {
            sessions: counts.sessions,
            devices: counts.devices,
            api_keys: counts.api_keys,
            connected_apps: counts.connected_apps,
        },
        deleted_name: erase::DELETED_NAME.into(),
        workspace_deletion_supported: true,
    })
}

/// What deleting my account would do. Changes nothing.
#[utoipa::path(get, path = "/account/deletion", operation_id = "getAccountDeletion",
    responses((status = 200, body = DeletionPreview), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn preview(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<DeletionPreview>> {
    let plan = plan_of(&st, &a).await?;
    Ok(Json(describe(&st, &plan).await?))
}

/// Mail a code to the account's own address that confirms deleting it.
#[utoipa::path(post, path = "/account/deletion/code", operation_id = "requestAccountDeletionCode",
    responses((status = 200, body = Done), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 429, body = ErrorBody)))]
async fn request_code(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
) -> ApiResult<Json<Done>> {
    let plan = plan_of(&st, &a).await?;
    signin::request_erase_code(&st, &ip, &plan.email, Lang::from_headers(&headers)).await?;
    Ok(Json(Done { done: true }))
}

fn refused(reason: Refusal, preview: DeletionPreview) -> Response {
    let error = match reason {
        Refusal::HandoverNeeded => "make another member owner of these workspaces first",
        Refusal::PreviewChanged => "what would be deleted has changed: look again",
        Refusal::WorkspaceDeletionUnsupported => {
            "a workspace you are the only member of cannot be deleted with your account yet"
        }
        Refusal::InProgress => "this account is already being deleted",
    };
    (
        StatusCode::CONFLICT,
        Json(DeletionRefused {
            error: error.into(),
            reason,
            preview,
        }),
    )
        .into_response()
}

/// Delete my account, with the mailed code. Signs out everywhere; what I wrote stays under
/// `deleted_name`.
#[utoipa::path(post, path = "/account/deletion", operation_id = "deleteAccount",
    request_body = DeleteRequest,
    responses((status = 200, body = Done), (status = 400, body = CodeRefused), (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody), (status = 409, body = DeletionRefused), (status = 429, body = ErrorBody)))]
async fn delete_account(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    ClientIp(ip): ClientIp,
    Json(b): Json<DeleteRequest>,
) -> ApiResult<Response> {
    // One deletion of an account at a time, on every replica: held until the answer, and let go
    // before it, whatever it is, so that a retry right after never finds it still held.
    let key = format!("erase-account:{}", a.account_id);
    let Some(lock) = crate::erase::Exclusive::take(&st.pg, &key).await? else {
        // Another request is erasing the account right now: what it would do cannot be read
        // while that runs, and the session is about to end.
        return match plan_of(&st, &a).await {
            Ok(plan) => match describe(&st, &plan).await {
                Ok(now) => Ok(refused(Refusal::InProgress, now)),
                Err(_) => Err(ApiError::unauthorized()),
            },
            Err(_) => Err(ApiError::unauthorized()),
        };
    };
    let erased = erase_locked(&st, &a, &ip, b).await;
    lock.release().await;
    let plan = match erased? {
        Erased::Refused(answer) => return Ok(answer),
        Erased::Done(plan) => plan,
    };
    // The store reviewers' account comes back empty, so that the next reviewer can sign in.
    if crate::review::is_address(&st, &plan.email)
        && let Err(e) = crate::review::provision(&st).await
    {
        tracing::error!(error = %e.1, "the review account could not be set up again");
    }
    tracing::info!("an account was deleted by its owner");
    let cookie = set_cookie(&st, None)?;
    let answer: WithCookie<Done> = (
        AppendHeaders(vec![(header::SET_COOKIE, cookie)]),
        Json(Done { done: true }),
    );
    Ok(answer.into_response())
}

/// What [`delete_account`] did while holding the account's lock.
enum Erased {
    /// Nothing was deleted: this is the answer.
    Refused(Response),
    /// The account is gone.
    Done(crate::erase::Plan),
}

async fn erase_locked(st: &AppState, a: &Authed, ip: &str, b: DeleteRequest) -> ApiResult<Erased> {
    let plan = plan_of(st, a).await?;
    let now = describe(st, &plan).await?;
    if plan
        .spaces
        .iter()
        .any(|s| outcome(s) == Outcome::HandoverNeeded)
    {
        return Ok(Erased::Refused(refused(Refusal::HandoverNeeded, now)));
    }
    let alone: BTreeSet<Uuid> = plan
        .spaces
        .iter()
        .filter(|s| s.alone())
        .map(|s| s.id)
        .collect();
    let ticked: BTreeSet<Uuid> = b.delete_workspaces.iter().copied().collect();
    if ticked != alone {
        return Ok(Erased::Refused(refused(Refusal::PreviewChanged, now)));
    }
    // The code last: a refusal above does not use it up.
    match signin::redeem_erase_code(st, ip, &plan.email, &b.code).await {
        Ok(()) => {}
        Err(ApiError(StatusCode::BAD_REQUEST, error)) => {
            let reason = CodeRefusal::BadCode;
            let answer = (StatusCode::BAD_REQUEST, Json(CodeRefused { error, reason }));
            return Ok(Erased::Refused(answer.into_response()));
        }
        Err(e) => return Err(e),
    }
    // The workspaces that go with them first, each finished or not at all: one stopped part way
    // is shown and opened nowhere, and goes with the next attempt.
    for ws in &alone {
        if let Err(e) = crate::erase_workspace::erase(st, *ws).await {
            tracing::error!(%ws, error = %e, "a workspace could not be deleted with its member");
            return Err(ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                "a workspace could not be deleted completely, and your account was kept. \
                 Your code is used up: send a new code and try again, which finishes it"
                    .into(),
            ));
        }
    }
    let plan = if alone.is_empty() {
        plan
    } else {
        plan_of(st, a).await?
    };
    erase::erase(st, &plan).await.map_err(ApiError::internal)?;
    Ok(Erased::Done(plan))
}
