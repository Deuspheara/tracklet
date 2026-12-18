//! Sync endpoints: WebSocket gateway, streaming bootstrap, range (gap repair), batch (lazy load).
use crate::authz;
use crate::sync_room::Room;
use crate::{error::*, hub::HubEvent, state::*};
use axum::{
    Router,
    body::{Body, Bytes},
    extract::{
        Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use futures::{FutureExt, StreamExt, stream::FuturesOrdered};
use model::*;
use protocol::*;
use serde::Deserialize;
use std::time::Duration;
use sync_server::Scope;
use sync_server::{AuthCtx, Session, understood};
use tokio::time::Instant;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/sync/ws", get(ws_upgrade))
        .route("/sync/bootstrap", get(bootstrap))
        .route("/sync/range", get(range))
        .route("/sync/batch", post(batch))
        .route("/sync/snapshots", get(crate::snapshots::manifest))
}

#[derive(Deserialize)]
pub struct WsQuery {
    pub workspace: Uuid,
}

async fn ws_upgrade(
    ws: WebSocketUpgrade,
    State(st): State<AppState>,
    Query(q): Query<WsQuery>,
) -> Response {
    ws.max_message_size(8 << 20)
        .on_upgrade(move |sock| gateway(sock, st, q.workspace))
}

/// Transactions a connection may have queued in the engine at once.
const MAX_INFLIGHT: usize = 256;
/// Before closing on a client there is no room for, which reconnects at once.
const FULL_PAUSE: Duration = Duration::from_secs(1);
/// Hello and a request for rows are small: a token, or some hundreds of ids.
const MAX_SMALL_BYTES: usize = 256 << 10;
type InFlight = std::pin::Pin<Box<dyn std::future::Future<Output = Vec<ServerMsg>> + Send>>;

/// How often a change held back by the rate limit asks again.
const PACE_RETRY: Duration = Duration::from_millis(20);
const BATCH_WINDOW: Duration = Duration::from_millis(5);
const IDLE_TIMEOUT: Duration = Duration::from_secs(40);

/// Merge contiguous Delta messages (5 ms batching window) into one.
pub fn coalesce(msgs: Vec<ServerMsg>) -> Vec<ServerMsg> {
    let mut out: Vec<ServerMsg> = Vec::with_capacity(msgs.len());
    for m in msgs {
        match (out.last_mut(), m) {
            (Some(ServerMsg::Delta(prev)), ServerMsg::Delta(next))
                if prev.to_sync_id == next.from_sync_id =>
            {
                prev.to_sync_id = next.to_sync_id;
                prev.actions.extend(next.actions);
            }
            (_, m) => out.push(m),
        }
    }
    out
}

async fn send_msgs(sock: &mut WebSocket, st: &AppState, msgs: Vec<ServerMsg>) -> bool {
    for m in coalesce(msgs) {
        let Ok(frame) = st.engine.codec.encode(&m) else {
            continue;
        };
        if sock
            .send(Message::Binary(Bytes::from(frame)))
            .await
            .is_err()
        {
            return false;
        }
    }
    true
}

async fn recv_frame(sock: &mut WebSocket) -> Option<Bytes> {
    loop {
        match sock.recv().await? {
            Ok(Message::Binary(b)) => return Some(b),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => continue, // ping/pong/text handled by the transport
        }
    }
}

fn decode(st: &AppState, frame: &[u8]) -> Result<ClientMsg, ()> {
    st.engine.codec.decode::<ClientMsg>(frame).map_err(|_| ())
}

/// The answer a change will get: the engine's, or the refusal its room came with.
fn submit(session: &Session, tx: Transaction, room: Room) -> InFlight {
    if let Some(error) = room.refused {
        let (tx_id, error) = (tx.tx_id, error.to_string());
        return Box::pin(std::future::ready(vec![ServerMsg::Nack { tx_id, error }]));
    }
    Box::pin(session.submit_tx_held(tx, Box::new(room)))
}

/// Send the answers of everything queued; `false` once the socket is gone.
async fn answer_queued(
    sock: &mut WebSocket,
    st: &AppState,
    inflight: &mut FuturesOrdered<InFlight>,
) -> bool {
    while let Some(reply) = inflight.next().await {
        if !send_msgs(sock, st, reply).await {
            return false;
        }
    }
    true
}

async fn gateway(mut sock: WebSocket, st: AppState, ws: Uuid) {
    metrics::gauge!("tracklet_ws_connections").increment(1.0);
    run_gateway(&mut sock, &st, ws).await;
    metrics::gauge!("tracklet_ws_connections").decrement(1.0);
    let _ = sock.send(Message::Close(None)).await;
    // Closing with frames unread resets the connection, which can lose answers just sent.
    let unread = async { while let Some(Ok(_)) = sock.recv().await {} };
    let _ = tokio::time::timeout(Duration::from_secs(2), unread).await;
}

async fn run_gateway(sock: &mut WebSocket, st: &AppState, ws: Uuid) {
    // 1. Handshake: the first frame is Hello carrying the token.
    let Ok(Some(frame)) = tokio::time::timeout(Duration::from_secs(10), recv_frame(sock)).await
    else {
        return;
    };
    let codec = &st.engine.codec;
    let Ok(hello) = codec.decode_within::<ClientMsg>(&frame, MAX_SMALL_BYTES) else {
        return;
    };
    let ClientMsg::Hello { token, .. } = &hello else {
        return;
    };
    let (ctx, auth): (AuthCtx, Authed) = match async {
        let a = st.authenticate(token).await?;
        // Connected apps use the public API, never the sync protocol.
        a.allowed_at(&axum::http::Method::GET, "/sync/ws")?;
        let ctx = st.ctx_for_read(&a, ws).await?;
        Ok::<_, ApiError>((ctx, a))
    }
    .await
    {
        Ok(c) => c,
        Err(_) => return reject_unauthorized(sock, st).await,
    };
    // Revocable credential: re-checked around every frame (`still_allowed`) for as long as it is open.
    let api_token = auth.is_api_token().then_some(auth.token_id);
    // A session is checked on sign-out announcements and idle ticks only (not on every frame).
    let token_id = auth.token_id;
    // Its own allowance: a sync that is catching up never uses up the one of HTTP calls.
    let limiter_key = [b"sync:".as_slice(), &hash_token(token)].concat();

    // 2. Subscribe first, then catch up: anything committed in between arrives via the hub and
    //    is deduplicated by the session's cursor.
    let mut rx = match st.hub.subscribe(ws).await {
        Ok(r) => r,
        Err(e) => {
            tracing::error!(error = %e, "bus subscribe failed");
            return;
        }
    };
    // A revocation between authentication and this subscription would not be announced to us.
    if !still_allowed(st, api_token).await {
        return reject_unauthorized(sock, st).await;
    }
    let mut session = match Session::hello(st.engine.clone(), ctx.clone(), &hello).await {
        Ok((s, msgs)) => {
            if !send_msgs(sock, st, msgs).await {
                return;
            }
            s
        }
        Err(msgs) => {
            let _ = send_msgs(sock, st, msgs).await;
            return;
        }
    };

    // 3. Live loop.
    let mut pending: Vec<ServerMsg> = vec![];
    let mut inflight: FuturesOrdered<InFlight> = FuturesOrdered::new();
    let mut flush_at: Option<Instant> = None;
    let mut last_rx = Instant::now();
    let mut last_presence = Instant::now() - Duration::from_secs(1);
    let mut presence_on = None;
    let mut idle = tokio::time::interval(Duration::from_secs(10));
    loop {
        let flush = async {
            match flush_at {
                Some(t) => tokio::time::sleep_until(t).await,
                None => std::future::pending::<()>().await,
            }
        };
        tokio::select! {
            frame = recv_frame(sock) => {
                last_rx = Instant::now();
                let Some(frame) = frame else { return };
                let Ok(msg) = decode(st, &frame) else { continue };
                // Nothing a revoked token sends is acted on, whichever replica revoked it.
                if !matches!(msg, ClientMsg::Tx(_) | ClientMsg::Presence(_))
                    && !still_allowed(st, api_token).await
                {
                    return reject_unauthorized(sock, st).await;
                }
                match msg {
                    ClientMsg::Presence(p) => {
                        // Keys come faster than others need to hear of them. Arriving and
                        // leaving are always passed on: what is not unsaid stands for a while.
                        if p.issue_id != presence_on || last_presence.elapsed() >= Duration::from_millis(100) {
                            if !still_allowed(st, api_token).await {
                                return reject_unauthorized(sock, st).await;
                            }
                            last_presence = Instant::now();
                            presence_on = p.issue_id;
                            let p = Presence { user_id: ctx.user_id, ..p };
                            if session.may_see_presence(&p).await {
                                st.hub.publish_presence(ws, &p).await;
                            }
                        }
                    }
                    ClientMsg::Tx(t) => {
                        // Enqueue now (order preserved), reply when the group commit lands.
                        // Also take every frame already buffered so a pipelined burst joins the
                        // same batch; never wait for more (no added latency for a lone edit).
                        // Reading stops at the first change over the allowance. Only its frame is
                        // kept, not the far larger decoded change. With no room for one, nothing
                        // from it on is taken: the connection closes once the earlier ones are
                        // answered, and the client sends the rest again. Nothing is refused.
                        let mut burst = vec![];
                        let mut held: Option<Bytes> = None;
                        let mut full = false;
                        let mut t = t;
                        match st.sync_room.take(ctx.user_id, &mut t) {
                            None => full = true,
                            Some(room) if st.limiter.allow(&limiter_key) => {
                                burst.push((t, room));
                                drop(frame);
                            }
                            Some(_) => {
                                drop(t);
                                held = Some(frame);
                            }
                        }
                        let mut others: Vec<ClientMsg> = vec![];
                        let mut closed = false;
                        while !full && held.is_none() && inflight.len() + burst.len() < MAX_INFLIGHT {
                            let Some(next) = recv_frame(sock).now_or_never() else { break };
                            let Some(next) = next else { closed = true; break };
                            match decode(st, &next) {
                                Ok(ClientMsg::Tx(mut t)) => {
                                    match st.sync_room.take(ctx.user_id, &mut t) {
                                        None => full = true,
                                        Some(room) if st.limiter.allow(&limiter_key) => {
                                            burst.push((t, room));
                                        }
                                        Some(_) => held = Some(next),
                                    }
                                }
                                Ok(other) => { others.push(other); break; }
                                Err(()) => continue,
                            }
                        }
                        // Checked after the whole burst is read: a frame that arrived after the
                        // revocation committed can never slip in behind an earlier check.
                        if !still_allowed(st, api_token).await {
                            return reject_unauthorized(sock, st).await;
                        }
                        for (t, room) in burst {
                            inflight.push_back(submit(&session, t, room));
                        }
                        // Too fast is slowed down, never refused: installed apps drop a refused
                        // change. Not reading meanwhile pushes back on the sender.
                        if let Some(frame) = held {
                            let Some(_place) = st.limiter.hold(ctx.user_id) else {
                                // No place left: say what was applied, then close. The client
                                // sends the rest again.
                                answer_queued(sock, st, &mut inflight).await;
                                return;
                            };
                            while !st.limiter.allow(&limiter_key) {
                                tokio::select! {
                                    Some(reply) = inflight.next(), if !inflight.is_empty() => {
                                        if !send_msgs(sock, st, reply).await { return; }
                                    }
                                    _ = tokio::time::sleep(PACE_RETRY) => {}
                                }
                            }
                            // The silence was ours: nothing was read meanwhile.
                            last_rx = Instant::now();
                            // Signed out or revoked while it waited.
                            if !still_allowed(st, Some(token_id)).await {
                                return reject_unauthorized(sock, st).await;
                            }
                            if let Ok(ClientMsg::Tx(mut t)) = decode(st, &frame) {
                                match st.sync_room.take(ctx.user_id, &mut t) {
                                    Some(room) => inflight.push_back(submit(&session, t, room)),
                                    None => full = true,
                                }
                            }
                        }
                        if full {
                            if answer_queued(sock, st, &mut inflight).await {
                                tokio::time::sleep(FULL_PAUSE).await;
                            }
                            return;
                        }
                        if closed { return; }
                        for other in others {
                            let reply = session.on_client(other).await;
                            if !send_msgs(sock, st, reply).await { return; }
                        }
                    }
                    other => {
                        let reply = session.on_client(other).await;
                        if !send_msgs(sock, st, reply).await { return; }
                    }
                }
            }
            Some(reply) = inflight.next(), if !inflight.is_empty() => {
                // Acks are latency critical: flush immediately, ahead of batched deltas.
                if !send_msgs(sock, st, reply).await { return; }
            }
            ev = rx.recv() => {
                match ev {
                    Ok(HubEvent::Packet(p)) => {
                        pending.extend(session.on_bus((*p).clone()).await);
                        if !pending.is_empty() && flush_at.is_none() { flush_at = Some(Instant::now() + BATCH_WINDOW); }
                    }
                    Ok(HubEvent::Presence(p)) => {
                        if p.user_id != ctx.user_id && session.may_see_presence(&p).await {
                            pending.push(ServerMsg::Presence(p));
                            if flush_at.is_none() { flush_at = Some(Instant::now() + BATCH_WINDOW); }
                        }
                    }
                    Ok(HubEvent::Revoked(id)) => {
                        if token_id == id {
                            return reject_unauthorized(sock, st).await;
                        }
                    }
                    // We fell behind the broadcast: the next packet reveals a hole and the session
                    // fills it from the log.
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(_) => return,
                }
            }
            _ = flush => {
                flush_at = None;
                // Data never flows to a revoked token, even if the bus announcement was lost.
                if !still_allowed(st, api_token).await {
                    return reject_unauthorized(sock, st).await;
                }
                let msgs = std::mem::take(&mut pending);
                if !send_msgs(sock, st, msgs).await { return; }
            }
            _ = idle.tick() => {
                if last_rx.elapsed() > IDLE_TIMEOUT { return; }
                if !still_allowed(st, Some(token_id)).await {
                    return reject_unauthorized(sock, st).await;
                }
            }
        }
    }
}

/// `None` = an interactive session, not re-checked per frame. Fails closed when the database cannot
/// answer: the client reconnects and authenticates again.
async fn still_allowed(st: &AppState, api_token: Option<Uuid>) -> bool {
    match api_token {
        Some(id) => st.token_alive(id).await.unwrap_or(false),
        None => true,
    }
}

async fn reject_unauthorized(sock: &mut WebSocket, st: &AppState) {
    let reject = ServerMsg::Reject {
        reason: RejectReason::Unauthorized,
        min_protocol_version: PROTOCOL_VERSION,
    };
    let _ = send_msgs(sock, st, vec![reject]).await;
}

// ---------- HTTP endpoints ----------

#[derive(Deserialize)]
pub struct WsParam {
    pub workspace: Uuid,
    /// The caller's `SCHEMA_HASH`; builds older than this parameter send none.
    #[serde(default)]
    pub schema: Option<u64>,
}

/// What the caller can decode. No `schema` means a build from before the parameter existed.
pub fn client_schema(schema: Option<u64>) -> ApiResult<ClientSchema> {
    match schema {
        None => Ok(ClientSchema::LEGACY),
        Some(h) => ClientSchema::of_hash(h)
            .ok_or_else(|| ApiError(StatusCode::CONFLICT, "schema mismatch".into())),
    }
}

fn octets(body: Vec<u8>) -> Response {
    ([(header::CONTENT_TYPE, "application/octet-stream")], body).into_response()
}

/// `GET /sync/bootstrap`: length-prefixed frames, highest priority first, ending with a Meta
/// frame the client validates before swapping its database in.
async fn bootstrap(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<WsParam>,
) -> ApiResult<Response> {
    authz::require_scope(a.scopes, Scope::Read, "read scope required")?;
    let schema = client_schema(q.schema)?;
    let ctx = st.ctx_for(&a, q.workspace).await?;
    let (sync_id, groups, mut rows) = st.engine.bootstrap(&ctx).await?;
    rows.retain(|r| schema.understands(r.model, &r.fields));
    let mut counts: std::collections::BTreeMap<ModelKind, u64> = Default::default();
    for r in &rows {
        *counts.entry(r.model).or_default() += 1;
    }
    let total = rows.len() as u64;
    let codec = st.engine.codec.clone();
    let mut frames: Vec<Result<Bytes, std::io::Error>> = vec![];
    for chunk in rows.chunks(500) {
        let f = codec
            .encode(&BootstrapFrame::Rows(chunk.to_vec()))
            .map_err(ApiError::internal)?;
        let mut v = Vec::new();
        write_length_prefixed(&mut v, &f);
        frames.push(Ok(Bytes::from(v)));
    }
    let meta = codec
        .encode(&BootstrapFrame::Meta {
            sync_id,
            groups,
            counts: counts.into_iter().collect(),
            total,
        })
        .map_err(ApiError::internal)?;
    let mut v = Vec::new();
    write_length_prefixed(&mut v, &meta);
    frames.push(Ok(Bytes::from(v)));
    Response::builder()
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(Body::from_stream(futures::stream::iter(frames)))
        .map_err(ApiError::internal)
}

#[derive(Deserialize)]
pub struct RangeQuery {
    pub workspace: Uuid,
    pub from: i64,
    pub to: i64,
    #[serde(default)]
    pub schema: Option<u64>,
}

/// `GET /sync/range?from=&to=`: filtered log range as length-prefixed `ServerMsg::Delta` frames.
async fn range(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<RangeQuery>,
) -> ApiResult<Response> {
    let schema = client_schema(q.schema)?;
    let ctx = st.ctx_for_read(&a, q.workspace).await?;
    let p = st.engine.principal(&ctx).await?;
    metrics::counter!("tracklet_gap_repairs_total").increment(1);
    let packets = match st.engine.range(&ctx, &p.groups, q.from, q.to).await {
        Ok(p) => p,
        Err(sync_server::EngineError::BadRequest(m)) => return Err(ApiError(StatusCode::GONE, m)),
        Err(e) => return Err(e.into()),
    };
    let mut out = Vec::new();
    for pk in packets {
        let f = st
            .engine
            .codec
            .encode(&ServerMsg::Delta(understood(pk, schema)))
            .map_err(ApiError::internal)?;
        write_length_prefixed(&mut out, &f);
    }
    Ok(octets(out))
}

/// `POST /sync/batch`: lazy loads (`[{model, index_key, value}]`), filtered by group.
async fn batch(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<WsParam>,
    body: Bytes,
) -> ApiResult<Response> {
    let ctx = st.ctx_for(&a, q.workspace).await?;
    let req: BatchRequest = st
        .engine
        .codec
        .decode_within(&body, MAX_SMALL_BYTES)
        .map_err(|e| ApiError::bad(e.to_string()))?;
    let schema = client_schema(q.schema)?;
    let mut rows = st.engine.batch(&ctx, &req).await?;
    rows.retain(|r| schema.understands(r.model, &r.fields));
    let f = st
        .engine
        .codec
        .encode(&BatchResponse { rows })
        .map_err(ApiError::internal)?;
    Ok(octets(f))
}
