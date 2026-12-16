//! One request against one workspace: who asks, what they may read, and how they write.
//!
//! Every web route that touches a workspace takes a `Workspace`. Reads go through it, so no
//! handler can see a row the caller may not; writes go through the engine, which checks
//! permissions again and puts the change in the sync log like any other client's.
//! Owns: `Workspace`. Depends on: `cache` (rows), `session` (who), `blocked` (what the caller
//! chose not to see), the engine (writes).
//! Not allowed: knowing about any one feature.
use super::blocked::Hidden;
use super::cache::{Entry, Key, Snapshot, Times};
use super::etag::{Question, Trace};
use super::retry::Retry;
use super::session::WebAuth;
use crate::authz::is_member;
use crate::{error::*, state::*};
use axum::{
    body::Body,
    extract::{FromRequestParts, Path, Request},
    http::{HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::Next,
    response::IntoResponse,
    response::Response,
};
use model::*;
use protocol::{Op, ServerMsg};
use serde::Deserialize;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};
use sync_server::{
    AuthCtx, CHANGED_SINCE, Expect, Principal, authz, principal_from, transaction_as,
};
use uuid::Uuid;

/// A workspace as one signed-in person sees it.
pub struct Workspace {
    st: AppState,
    ctx: AuthCtx,
    principal: Principal,
    snapshot: Arc<Snapshot>,
    hidden: Hidden,
    retry: Retry,
    trace: Arc<Trace>,
    answered: Option<Answer>,
    pub auth: Authed,
}

/// The header saying up to which point of the log an answer holds the workspace's data.
const CURSOR_HEADER: &str = "x-tracklet-cursor";

/// What a request about a workspace has to say on its answer.
#[derive(Clone, Default)]
struct Answer(Arc<Said>);

#[derive(Default)]
struct Said {
    /// Zero until the request has a workspace's rows: a log starts after it.
    cursor: AtomicI64,
    /// A read, and what it looks at as it goes.
    read: OnceLock<(Question, Arc<Trace>)>,
    /// The tag of an answer the client holds already.
    unchanged: OnceLock<String>,
}

/// Puts on each answer that read or wrote a workspace the point of the log it reflects, and on a
/// read its tag; says "not modified" for a read whose tag still stands.
pub async fn annotate(mut request: Request, next: Next) -> Response {
    let answer = Answer::default();
    request.extensions_mut().insert(answer.clone());
    let mut response = next.run(request).await;
    let said = answer.0;
    let tag = if let Some(held) = said.unchanged.get() {
        response = StatusCode::NOT_MODIFIED.into_response();
        *response.body_mut() = Body::empty();
        response.headers_mut().remove(header::CONTENT_TYPE);
        Some(held.clone())
    } else if response.status() == StatusCode::OK {
        let read = said.read.get();
        read.and_then(|(question, trace)| question.tag(trace))
    } else {
        None
    };
    if let Some(tag) = tag.and_then(|t| HeaderValue::from_str(&t).ok()) {
        response.headers_mut().insert(header::ETAG, tag);
    }
    let cursor = said.cursor.load(Ordering::Relaxed);
    if cursor > 0 {
        response
            .headers_mut()
            .insert(CURSOR_HEADER, HeaderValue::from(cursor));
    }
    response
}

#[derive(Deserialize)]
struct WorkspacePath {
    ws: Uuid,
}

impl FromRequestParts<AppState> for Workspace {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        let WebAuth(auth) = WebAuth::from_request_parts(parts, st).await?;
        let Path(path) = Path::<WorkspacePath>::from_request_parts(parts, st)
            .await
            .map_err(|_| ApiError::not_found("workspace not found"))?;
        let mut workspace = Workspace::open(st.clone(), auth, path.ws).await?;
        workspace.answered = parts.extensions.get::<Answer>().cloned();
        workspace.say_cursor();
        if parts.method == Method::GET {
            workspace.compare(parts)?;
        }
        workspace.retry = Retry::read(&parts.headers, path.ws, workspace.user_id())?;
        Ok(workspace)
    }
}

impl Workspace {
    pub async fn open(st: AppState, auth: Authed, ws: Uuid) -> ApiResult<Workspace> {
        if auth.workspace_lock.is_some_and(|l| l != ws) {
            return Err(ApiError::forbidden(
                "session is scoped to another workspace",
            ));
        }
        let ctx = context(&auth, ws);
        // A stranger must not make the server load a workspace into memory, or bring one up to
        // date. Someone the rows already held name as a member needs no question asked; anyone
        // else is looked up in the database first. Either way it is the rows as of now that
        // decide, below, so a member removed a moment ago is refused at once.
        let known = st
            .web
            .cache
            .held(ws)
            .is_some_and(|held| is_member(principal_of(&ctx, &held).role));
        if !known && !is_member(st.engine.principal(&ctx).await?.role) {
            return Err(not_a_member());
        }
        let snapshot = st.web.cache.current(&st.store, ws).await?;
        let principal = principal_of(&ctx, &snapshot);
        if !is_member(principal.role) {
            return Err(not_a_member());
        }
        let hidden = Hidden::of(auth.account_id, &snapshot);
        Ok(Workspace {
            hidden,
            st,
            ctx,
            principal,
            snapshot,
            retry: Retry::read(&Default::default(), ws, auth.account_id)?,
            trace: Arc::default(),
            answered: None,
            auth,
        })
    }

    /// For a read: stop here if the client holds the answer already, else note what is read.
    fn compare(&self, parts: &Parts) -> ApiResult<()> {
        // What the caller may read comes from their memberships, whatever else is read.
        self.trace.rows(ModelKind::Membership);
        // And what they see of it from whom they blocked.
        self.trace.rows(ModelKind::UserBlock);
        let Some(Answer(said)) = &self.answered else {
            return Ok(());
        };
        let asked = (
            self.ctx.workspace_id,
            self.ctx.user_id,
            // Narrower scopes may be shown less.
            self.auth.scopes,
            parts.uri.path_and_query().map(|a| a.as_str()),
        );
        let question = Question::new(asked, self.snapshot.clone(), self.st.engine.clock.now_ms());
        let offered = parts.headers.get(header::IF_NONE_MATCH);
        let offered = offered.and_then(|h| h.to_str().ok());
        if let Some(tag) = offered.and_then(|tags| question.standing(tags)) {
            let _ = said.unchanged.set(tag);
            return Err(ApiError(StatusCode::NOT_MODIFIED, String::new()));
        }
        let _ = said.read.set((question, self.trace.clone()));
        Ok(())
    }

    pub fn id(&self) -> Uuid {
        self.ctx.workspace_id
    }

    pub fn user_id(&self) -> Uuid {
        self.ctx.user_id
    }

    pub fn role(&self) -> i64 {
        self.principal.role.unwrap_or(ROLE_GUEST)
    }

    /// What the caller may read.
    pub fn principal(&self) -> &Principal {
        &self.principal
    }

    /// The server itself, for what the rows do not hold. A read that comes here gets no tag.
    pub fn state(&self) -> &AppState {
        self.trace.elsewhere();
        &self.st
    }

    /// The server, for what is written beside a row and only changes when the rows do (who was
    /// behind it): unlike `state`, the read keeps its tag.
    pub(in crate::web) fn beside_rows(&self) -> &AppState {
        &self.st
    }

    pub fn now_ms(&self) -> i64 {
        self.trace.clock();
        self.st.engine.clock.now_ms()
    }

    /// The rows of `model` the caller may read.
    /// Every row, those the caller may not read too: for a rule that must count them, never
    /// for an answer.
    pub(in crate::web) fn every_row(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn entries(&self, model: ModelKind) -> impl Iterator<Item = &Entry> {
        self.trace.rows(model);
        self.snapshot
            .entries(model)
            .filter(|e| authz::can_read(&self.principal, &e.row.groups))
            .filter_map(|e| self.hidden.through(e))
    }

    pub fn rows(&self, model: ModelKind) -> impl Iterator<Item = &Row> {
        self.entries(model).map(|e| &e.row)
    }

    /// One row, if it exists and the caller may read it.
    pub fn row(&self, model: ModelKind, id: Uuid) -> Option<&Row> {
        self.entry(model, id).map(|e| &e.row)
    }

    /// The rows of `model` whose `field` holds `key`, looked up rather than searched for.
    fn matching(
        &self,
        model: ModelKind,
        field: &'static str,
        key: Key,
    ) -> impl Iterator<Item = &Entry> {
        self.trace.rows(model);
        self.snapshot
            .matching(model, field, key)
            .filter(|e| authz::can_read(&self.principal, &e.row.groups))
            .filter_map(|e| self.hidden.through(e))
    }

    /// The rows of `model` whose `field` points at `id`.
    pub fn entries_of(
        &self,
        model: ModelKind,
        field: &'static str,
        id: Uuid,
    ) -> impl Iterator<Item = &Entry> {
        self.matching(model, field, Key::Id(id))
    }

    pub fn rows_of(
        &self,
        model: ModelKind,
        field: &'static str,
        id: Uuid,
    ) -> impl Iterator<Item = &Row> {
        self.entries_of(model, field, id).map(|e| &e.row)
    }

    /// The rows of `model` whose `field` is the number `number`.
    pub fn rows_numbered(
        &self,
        model: ModelKind,
        field: &'static str,
        number: i64,
    ) -> impl Iterator<Item = &Row> {
        self.matching(model, field, Key::Int(number))
            .map(|e| &e.row)
    }

    /// One row with what is kept beside it, if it exists and the caller may read it.
    pub fn entry(&self, model: ModelKind, id: Uuid) -> Option<&Entry> {
        self.trace.rows(model);
        self.snapshot
            .entry(model, id)
            .filter(|e| authz::can_read(&self.principal, &e.row.groups))
            .and_then(|e| self.hidden.through(e))
    }

    /// One row as it is kept, whoever the caller blocked: only for writing it again elsewhere,
    /// where a placeholder would replace the text for everyone. Never part of an answer.
    pub fn stored(&self, model: ModelKind, id: Uuid) -> Option<&Row> {
        self.trace.rows(model);
        self.snapshot
            .entry(model, id)
            .filter(|e| authz::can_read(&self.principal, &e.row.groups))
            .map(|e| &e.row)
    }

    /// Whether the row is hidden from the caller, or shown without its text, by a block.
    pub fn hides(&self, model: ModelKind, id: Uuid) -> bool {
        self.hidden.covers(model, id)
    }

    /// When issues changed: look up only those the caller was given.
    pub fn issue_times(&self) -> Arc<Times> {
        self.trace.rows(ModelKind::IssueActivity);
        self.snapshot.issue_times()
    }

    /// The id of something this request makes: the same again when the request is repeated.
    pub fn new_id(&mut self) -> Uuid {
        self.retry.new_id()
    }

    /// Apply `ops` as the caller, all or nothing, then read the workspace again so that what
    /// follows sees the change.
    pub async fn write(&mut self, ops: Vec<Op>) -> ApiResult<()> {
        self.write_expecting(ops, vec![]).await
    }

    /// [`Workspace::write`], refused (409) unless each row of `expect` is still as it was read.
    pub async fn write_expecting(&mut self, ops: Vec<Op>, expect: Vec<Expect>) -> ApiResult<()> {
        if ops.is_empty() {
            return Ok(());
        }
        if ops.iter().any(|op| self.hidden.unwritable(op)) {
            return Err(ApiError(
                StatusCode::CONFLICT,
                "unblock the person who wrote this before changing its text".into(),
            ));
        }
        let tx = transaction_as(self.retry.tx_id(), ops);
        match self
            .st
            .engine
            .mutate_expecting(&self.ctx, tx, expect)
            .await?
        {
            ServerMsg::Ack { .. } => {}
            ServerMsg::Nack { error, .. } if error == CHANGED_SINCE => {
                return Err(ApiError(StatusCode::CONFLICT, error));
            }
            ServerMsg::Nack { error, .. } => {
                return Err(ApiError(StatusCode::UNPROCESSABLE_ENTITY, error));
            }
            _ => return Err(ApiError::internal("unexpected reply")),
        }
        self.snapshot = self.st.web.cache.current(&self.st.store, self.id()).await?;
        self.hidden = Hidden::of(self.ctx.user_id, &self.snapshot);
        self.say_cursor();
        Ok(())
    }

    fn say_cursor(&self) {
        if let Some(slot) = &self.answered {
            slot.0.cursor.store(self.snapshot.cursor, Ordering::Relaxed);
        }
    }
}

/// Whether the rows of `ws` already in memory show the caller as a member who may read `issue`,
/// without asking the database anything. For what changes nothing and answers nothing: those rows
/// may be a moment old.
pub fn held_allows(st: &AppState, auth: &Authed, ws: Uuid, issue: Option<Uuid>) -> bool {
    if auth.workspace_lock.is_some_and(|l| l != ws) {
        return false;
    }
    let Some(held) = st.web.cache.held(ws) else {
        return false;
    };
    let principal = principal_of(&context(auth, ws), &held);
    is_member(principal.role)
        && issue.is_none_or(|id| {
            held.entry(ModelKind::Issue, id)
                .is_some_and(|e| authz::can_read(&principal, &e.row.groups))
        })
}

fn context(auth: &Authed, ws: Uuid) -> AuthCtx {
    AuthCtx {
        user_id: auth.account_id,
        workspace_id: ws,
        scopes: auth.scopes,
        system: false,
        token: None,
    }
}

fn not_a_member() -> ApiError {
    ApiError::forbidden("not a member of this workspace")
}

/// What the caller's membership rows let them read.
pub fn principal_of(ctx: &AuthCtx, snapshot: &Snapshot) -> Principal {
    let memberships: Vec<Row> = snapshot
        .matching(ModelKind::Membership, "user_id", Key::Id(ctx.user_id))
        .map(|e| e.row.clone())
        .collect();
    principal_from(ctx, &memberships)
}
