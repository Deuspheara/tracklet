//! Async runtime around [`ClientCore`]: one WebSocket per workspace, reconnect with exponential
//! backoff + full jitter, bootstrap (snapshots → streaming fallback), batched persistence off the
//! caller's path, lazy batch loading, presence, heartbeat. Tasks, timers and the socket come from
//! `runtime/native.rs` or, in the browser, `runtime/web.rs`.
//!
//! Threading model: IO tasks only *decode* and queue messages (`inbox`); `pump()` applies them
//! to the core in one go. The desktop calls `pump()` at most once per frame; headless clients
//! pump immediately.
use crate::*;
use model::*;
use parking_lot::Mutex;
use protocol::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::Notify;
use uuid::Uuid;
use web_time::{Instant, SystemTime, UNIX_EPOCH};

#[cfg_attr(target_family = "wasm", path = "runtime/web.rs")]
#[cfg_attr(not(target_family = "wasm"), path = "runtime/native.rs")]
mod platform;
use platform::{Frame, PersistSender, SocketTx, Ticker};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone)]
pub struct RuntimeConfig {
    pub base_url: String,
    pub token: String,
    pub workspace_id: Uuid,
    pub user_id: Uuid,
    pub client_id: Uuid,
    /// Apply incoming messages immediately (headless) instead of waiting for `pump()` (UI).
    pub immediate: bool,
    pub codec: Codec,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub conn: Option<Conn>,
    pub cursor: i64,
    pub pending: usize,
    pub inflight: usize,
    pub p50_ms: Option<u32>,
    pub p95_ms: Option<u32>,
    pub reconnects: u64,
    pub bootstraps: u64,
    pub last_error: Option<String>,
}

pub struct Shared {
    pub core: Mutex<ClientCore>,
    inbox: Mutex<Vec<ServerMsg>>,
    wake: Notify,
    net_changed: Notify,
    loader: Mutex<BatchLoader>,
    pub presence: Mutex<HashMap<Uuid, (Presence, Instant)>>,
    persist_tx: Mutex<Option<PersistSender>>,
    on_change: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    reconnects: AtomicU64,
    bootstraps: AtomicU64,
    last_error: Mutex<Option<String>>,
    toasts: Mutex<Vec<String>>,
    stop: AtomicBool,
    cfg: RuntimeConfig,
    http: reqwest::Client,
    /// When presence was last sent. `None` at first: a browser's clock starts at the page's
    /// load, so no instant can be dated before it.
    last_presence: Mutex<Option<Instant>>,
    /// What was last said of the issue in front of this person, to say again; `None` once left.
    standing: Mutex<Option<Presence>>,
    prefer_streaming: AtomicBool,
    /// Open `sync.client.tx` spans, from first send to ack/nack (their duration is the round trip).
    tx_spans: Mutex<HashMap<Uuid, tracing::Span>>,
}

#[derive(Clone)]
pub struct SyncHandle(pub Arc<Shared>);

impl SyncHandle {
    /// Start the runtime on the current tokio runtime (the page's event loop in a browser).
    /// `store` is hydrated first (if any).
    pub async fn start(cfg: RuntimeConfig, mut store: Option<Box<dyn LocalStore>>) -> SyncHandle {
        let mut core = ClientCore::new(cfg.workspace_id, cfg.user_id, cfg.client_id);
        let mut loader = BatchLoader::default();
        if let Some(s) = store.as_mut() {
            match s.load() {
                Ok(Some(st)) => {
                    for (m, f, v) in st.loaded_keys {
                        loader.mark_loaded(m, &f, v);
                    }
                    core.hydrate(st.rows, st.cursor, st.groups, st.outbox);
                    // hydration is not new information: nothing to persist
                    let _ = core.take_persist();
                }
                Ok(None) => {}
                Err(e) => tracing::warn!(error = %e, "local store load failed; starting empty"),
            }
        }
        let http = platform::http_client();
        let shared = Arc::new(Shared {
            core: Mutex::new(core),
            inbox: Mutex::new(vec![]),
            wake: Notify::new(),
            net_changed: Notify::new(),
            loader: Mutex::new(loader),
            presence: Mutex::new(HashMap::new()),
            persist_tx: Mutex::new(None),
            on_change: Mutex::new(None),
            reconnects: AtomicU64::new(0),
            bootstraps: AtomicU64::new(0),
            last_error: Mutex::new(None),
            toasts: Mutex::new(vec![]),
            stop: AtomicBool::new(false),
            cfg,
            http,
            last_presence: Mutex::new(None),
            standing: Mutex::new(None),
            prefer_streaming: AtomicBool::new(false),
            tx_spans: Mutex::new(HashMap::new()),
        });
        if let Some(s) = store {
            *shared.persist_tx.lock() = Some(platform::start_persist(s));
        }
        let h = SyncHandle(shared.clone());
        platform::spawn(connection_loop(shared.clone()));
        platform::spawn(housekeeping(shared.clone()));
        h
    }

    /// Connection settings (server URL, bearer token, workspace) for sibling HTTP calls.
    pub fn config(&self) -> &RuntimeConfig {
        &self.0.cfg
    }

    pub fn shutdown(&self) {
        self.0.stop.store(true, Ordering::SeqCst);
        self.0.wake.notify_waiters();
        self.0.net_changed.notify_waiters();
    }

    /// UI callback fired when queued messages are waiting for `pump()` (schedule a frame).
    pub fn set_on_change(&self, f: impl Fn() + Send + Sync + 'static) {
        *self.0.on_change.lock() = Some(Arc::new(f));
    }

    /// Apply queued server messages to the core (once per frame in the UI). Returns whether
    /// anything was applied.
    pub fn pump(&self) -> bool {
        pump(&self.0)
    }

    /// Run `f` with the core locked (reads and local mutations).
    pub fn with_core<R>(&self, f: impl FnOnce(&mut ClientCore) -> R) -> R {
        let r = f(&mut self.0.core.lock());
        self.0.wake.notify_one(); // flush outgoing
        r
    }

    /// Quiet notices (rejected changes etc.) accumulated since the last call.
    pub fn drain_toasts(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.toasts.lock())
    }

    /// Read the core without waking the connection task (rendering path).
    pub fn read<R>(&self, f: impl FnOnce(&ClientCore) -> R) -> R {
        f(&self.0.core.lock())
    }

    /// Fresh presence entries (other users viewing/typing), newest state per user.
    pub fn presence_for(&self, issue: Uuid) -> Vec<Presence> {
        self.0
            .presence
            .lock()
            .values()
            .filter(|(p, at)| p.issue_id == Some(issue) && at.elapsed() < PRESENCE_TTL)
            .map(|(p, at)| Presence {
                typing: p.typing && at.elapsed() < PRESENCE_TYPING,
                ..p.clone()
            })
            .collect()
    }

    pub fn status(&self) -> Status {
        let c = self.0.core.lock();
        Status {
            conn: Some(c.conn),
            cursor: c.cursor,
            pending: c.pending_count(),
            inflight: c.inflight_count(),
            p50_ms: c.latency.percentile(0.5),
            p95_ms: c.latency.percentile(0.95),
            reconnects: self.0.reconnects.load(Ordering::Relaxed),
            bootstraps: self.0.bootstraps.load(Ordering::Relaxed),
            last_error: self.0.last_error.lock().clone(),
        }
    }

    /// The OS reported a network change or the machine woke up: reconnect now.
    pub fn network_changed(&self) {
        self.0.net_changed.notify_waiters();
    }

    pub fn want(&self, model: ModelKind, field: &str, value: Uuid) {
        self.0.loader.lock().want(model, field, value);
        self.0.wake.notify_one();
    }

    pub fn prefetch_focus(&self, ordered: &[Uuid], focused: usize) {
        prefetch_issue_focus(&mut self.0.loader.lock(), ordered, focused, 3);
        self.0.wake.notify_one();
    }

    /// Say which issue is open (or that none is). While one is, it is said again every
    /// `PRESENCE_BEAT_SECS`, and to whoever arrives on it.
    pub fn send_presence(&self, issue_id: Option<Uuid>, typing: bool, cursor: Option<u32>) {
        let p = Presence {
            user_id: self.0.cfg.user_id,
            issue_id,
            typing,
            cursor,
        };
        let moved = {
            let mut standing = self.0.standing.lock();
            let moved = standing.as_ref().and_then(|s| s.issue_id) != issue_id;
            *standing = issue_id.map(|_| p.clone());
            moved
        };
        // Keys come faster than others need to hear of them. Arriving and leaving are always
        // said: what is not unsaid stands for a long while.
        if !moved
            && self
                .0
                .last_presence
                .lock()
                .is_some_and(|at| at.elapsed() < Duration::from_millis(100))
        {
            return;
        }
        announce(&self.0, p);
    }

    /// Block until the connection is live and nothing is outstanding (tests, benches).
    pub async fn wait_quiescent(&self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        while Instant::now() < end {
            self.pump();
            if self.read(|c| c.conn == Conn::Live && c.is_quiescent()) {
                return true;
            }
            platform::sleep(Duration::from_millis(5)).await;
        }
        false
    }
}

const PRESENCE_BEAT: Duration = Duration::from_secs(protocol::PRESENCE_BEAT_SECS);
const PRESENCE_TTL: Duration = Duration::from_secs(protocol::PRESENCE_TTL_SECS);
const PRESENCE_TYPING: Duration = Duration::from_secs(protocol::PRESENCE_TYPING_SECS);

fn announce(sh: &Shared, p: Presence) {
    *sh.last_presence.lock() = Some(Instant::now());
    sh.core.lock().queue_control(ClientMsg::Presence(p));
    sh.wake.notify_one();
}

/// Say again where this person is, without claiming that they are still typing.
fn say_again(sh: &Shared) {
    let standing = sh.standing.lock().clone();
    if let Some(p) = standing {
        announce(sh, Presence { typing: false, ..p });
    }
}

fn pump(sh: &Shared) -> bool {
    let msgs: Vec<ServerMsg> = std::mem::take(&mut *sh.inbox.lock());
    let mut did = !msgs.is_empty();
    // Someone who has just arrived where this person is would not hear of them before the next
    // beat: they are told at once.
    let mut arrived = false;
    let events;
    {
        let mut core = sh.core.lock();
        let now = now_ms();
        for m in msgs {
            if let ServerMsg::Presence(p) = &m {
                let here = sh.standing.lock().as_ref().and_then(|s| s.issue_id);
                let before = sh
                    .presence
                    .lock()
                    .insert(p.user_id, (p.clone(), Instant::now()));
                let was_there = before.is_some_and(|(old, at)| {
                    old.issue_id == p.issue_id && at.elapsed() < PRESENCE_TTL
                });
                arrived |= here.is_some()
                    && p.issue_id == here
                    && p.user_id != sh.cfg.user_id
                    && !was_there;
                continue;
            }
            match &m {
                ServerMsg::Delta(p) => {
                    let _g = tracing::info_span!(
                        "sync.client.delta",
                        from_sync_id = p.from_sync_id,
                        to_sync_id = p.to_sync_id,
                        actions = p.actions.len()
                    )
                    .entered();
                    core.on_server(m, now);
                }
                ServerMsg::Ack { tx_id, sync_id } => {
                    if let Some(sp) = sh.tx_spans.lock().remove(tx_id) {
                        sp.record("sync_id", *sync_id);
                        sp.in_scope(|| tracing::debug!("ack"));
                    }
                    core.on_server(m, now);
                }
                ServerMsg::Nack { tx_id, error } => {
                    if let Some(sp) = sh.tx_spans.lock().remove(tx_id) {
                        sp.in_scope(|| tracing::warn!(%error, "nack"));
                    }
                    core.on_server(m, now);
                }
                _ => core.on_server(m, now),
            }
        }
        events = core.take_events();
        if let Some(tx) = sh.persist_tx.lock().as_ref() {
            let b = core.take_persist();
            if !b.is_empty() {
                tx.send(b);
                did = true;
            }
        }
    }
    if arrived {
        say_again(sh);
    }
    for e in &events {
        match e {
            Event::NeedBootstrap => {
                sh.wake.notify_one();
                sh.core.lock().queue_bootstrap_flag();
            }
            Event::Fatal(r) => {
                *sh.last_error.lock() = Some(format!("server refused connection: {r:?}"))
            }
            Event::Toast(t) => sh.toasts.lock().push(t.clone()),
        }
    }
    did
}

fn notify_ui(sh: &Shared) {
    if let Some(f) = sh.on_change.lock().clone() {
        f();
    }
}

async fn housekeeping(sh: Arc<Shared>) {
    // Lazy batch loads, latency reports, persistence of local-only changes (outbox).
    let mut last_report = Instant::now();
    let mut last_wall = Instant::now();
    while !sh.stop.load(Ordering::SeqCst) {
        platform::sleep(platform::HOUSEKEEPING).await;
        // lazy loading: one request per tick for everything wanted since the last tick
        let batch = sh.loader.lock().take_batch();
        if let Some(req) = batch {
            let sh2 = sh.clone();
            platform::spawn(async move {
                let url = sync_url(&sh2.cfg, "batch");
                let body = sh2.cfg.codec.encode(&req).unwrap_or_default();
                let res = sh2
                    .http
                    .post(url)
                    .bearer_auth(&sh2.cfg.token)
                    .body(body)
                    .send()
                    .await;
                let rows = match res {
                    Ok(r) if r.status().is_success() => r
                        .bytes()
                        .await
                        .ok()
                        .and_then(|b| sh2.cfg.codec.decode::<BatchResponse>(&b).ok()),
                    _ => None,
                };
                match rows {
                    Some(resp) => {
                        sh2.core.lock().install_lazy(resp.rows);
                        sh2.loader.lock().on_response(&req);
                        let _ = pump(&sh2);
                        notify_ui(&sh2);
                    }
                    None => sh2.loader.lock().on_failure(&req),
                }
            });
        }
        if last_report.elapsed() > Duration::from_secs(10) {
            last_report = Instant::now();
            // Reported through the debug panel / Prometheus (server side histogram by sample endpoint).
        }
        let due = sh
            .last_presence
            .lock()
            .is_some_and(|at| at.elapsed() >= PRESENCE_BEAT);
        if due && sh.core.lock().conn == Conn::Live {
            say_again(&sh);
        }
        // wake-from-sleep detection: a long gap between ticks means the machine slept
        if last_wall.elapsed() > platform::SLEEP_GAP {
            sh.net_changed.notify_waiters();
        }
        last_wall = Instant::now();
    }
}

/// `GET`/`POST /sync/<endpoint>` of this workspace, naming the schema this build decodes.
fn sync_url(cfg: &RuntimeConfig, endpoint: &str) -> String {
    format!(
        "{}/sync/{endpoint}?workspace={}&schema={SCHEMA_HASH}",
        cfg.base_url, cfg.workspace_id
    )
}

async fn http_get_stream(sh: &Shared, url: String) -> Result<Vec<u8>, String> {
    let r = sh
        .http
        .get(url)
        .bearer_auth(&sh.cfg.token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status()));
    }
    r.bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| e.to_string())
}

/// Streaming fallback bootstrap: Rows frames then a Meta frame whose counts we validate
/// before swapping anything in.
async fn bootstrap_stream(sh: &Shared) -> Result<(), String> {
    let url = sync_url(&sh.cfg, "bootstrap");
    let bytes = http_get_stream(sh, url).await?;
    let mut buf = bytes;
    let (mut rows, mut meta) = (vec![], None);
    while let Some(f) = read_length_prefixed(&mut buf) {
        match sh
            .cfg
            .codec
            .decode::<BootstrapFrame>(&f)
            .map_err(|e| e.to_string())?
        {
            BootstrapFrame::Rows(r) => rows.extend(r),
            m @ BootstrapFrame::Meta { .. } => meta = Some(m),
        }
    }
    let Some(BootstrapFrame::Meta {
        sync_id,
        groups,
        total,
        ..
    }) = meta
    else {
        return Err("bootstrap ended without a metadata frame".into());
    };
    if total != rows.len() as u64 {
        return Err(format!(
            "bootstrap truncated: {} of {total} rows",
            rows.len()
        ));
    }
    sh.core.lock().install_bootstrap(sync_id, groups, rows);
    sh.bootstraps.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

/// Snapshot bootstrap: download the per-group snapshots in parallel (presigned URLs).
async fn bootstrap_snapshots(sh: &Shared) -> Result<(), String> {
    let url = sync_url(&sh.cfg, "snapshots");
    let r = sh
        .http
        .get(url)
        .bearer_auth(&sh.cfg.token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("no snapshots: HTTP {}", r.status()));
    }
    let j: serde_json::Value = r.json().await.map_err(|e| e.to_string())?;
    let missing = j["missing"].as_array().map_or(0, Vec::len);
    let groups: Vec<(Uuid, String)> = j["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            Some((
                g["group"].as_str()?.parse().ok()?,
                g["url"].as_str()?.to_string(),
            ))
        })
        .collect();
    if missing > 0 || groups.is_empty() {
        return Err("snapshots incomplete".into());
    }
    let all_groups: Vec<Uuid> = j["all_groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g.as_str()?.parse().ok())
        .collect();
    let fetches = groups.iter().map(|(g, url)| {
        let http = sh.http.clone();
        let (g, url) = (*g, url.clone());
        async move {
            let bytes = http
                .get(url)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .bytes()
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>((g, bytes.to_vec()))
        }
    });
    let results = futures::future::join_all(fetches).await;
    let mut parts = vec![];
    for r in results {
        let (g, mut buf) = r?;
        let (mut rows, mut at) = (vec![], None);
        while let Some(f) = read_length_prefixed(&mut buf) {
            match sh
                .cfg
                .codec
                .decode::<BootstrapFrame>(&f)
                .map_err(|e| e.to_string())?
            {
                BootstrapFrame::Rows(r) => rows.extend(r),
                BootstrapFrame::Meta { sync_id, total, .. } => {
                    if total != rows.len() as u64 {
                        return Err("snapshot truncated".into());
                    }
                    at = Some(sync_id);
                }
            }
        }
        parts.push((g, at.ok_or("snapshot without metadata")?, rows));
    }
    sh.core.lock().install_snapshots(all_groups, parts);
    sh.bootstraps.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

async fn do_bootstrap(sh: &Shared) -> Result<(), String> {
    if !sh.prefer_streaming.swap(false, Ordering::SeqCst) && bootstrap_snapshots(sh).await.is_ok() {
        // Snapshots may predate an access change; if the server asks again we stream instead.
        sh.prefer_streaming.store(true, Ordering::SeqCst);
        return Ok(());
    }
    bootstrap_stream(sh).await
}

fn ws_url(sh: &Shared) -> String {
    let base = sh
        .cfg
        .base_url
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    format!("{base}/sync/ws?workspace={}", sh.cfg.workspace_id)
}

async fn connection_loop(sh: Arc<Shared>) {
    let mut attempt = 0u32;
    while !sh.stop.load(Ordering::SeqCst) {
        let needs_bootstrap = sh.core.lock().cursor == 0 || sh.core.lock().take_bootstrap_flag();
        if needs_bootstrap {
            if let Err(e) = do_bootstrap(&sh).await {
                *sh.last_error.lock() = Some(format!("bootstrap: {e}"));
                backoff(&sh, &mut attempt).await;
                continue;
            }
            notify_ui(&sh);
        }
        match session(&sh).await {
            Ok(was_live) => {
                if was_live {
                    attempt = 0;
                }
            }
            Err(e) => *sh.last_error.lock() = Some(e),
        }
        {
            let mut c = sh.core.lock();
            c.on_disconnect();
        }
        sh.reconnects.fetch_add(1, Ordering::Relaxed);
        notify_ui(&sh);
        if sh.stop.load(Ordering::SeqCst) {
            break;
        }
        backoff(&sh, &mut attempt).await;
    }
}

/// Exponential backoff with full jitter; an OS network-change event cuts the wait short.
async fn backoff(sh: &Shared, attempt: &mut u32) {
    let cap = Duration::from_secs(15);
    let base = Duration::from_millis(250);
    let max = (base * 2u32.saturating_pow((*attempt).min(8))).min(cap);
    *attempt += 1;
    let wait = Duration::from_millis(rand::random_range(0..=max.as_millis() as u64));
    tokio::select! {
        _ = platform::sleep(wait) => {}
        _ = sh.net_changed.notified() => { *attempt = 0; }
    }
}

/// One WebSocket session. Returns whether it reached the live state.
async fn session(sh: &Arc<Shared>) -> Result<bool, String> {
    let (mut tx, mut rx) = platform::connect(ws_url(sh)).await?;
    let hello = sh.core.lock().begin_handshake(sh.cfg.token.clone());
    tx.send(sh.cfg.codec.encode(&hello).map_err(|e| e.to_string())?)
        .await?;
    let mut was_live = false;
    let mut last_rx = Instant::now();
    let mut tick = Ticker::new(Duration::from_millis(50));
    loop {
        tokio::select! {
            m = rx.next() => {
                let Some(m) = m else { return Ok(was_live) };
                let m = m?;
                last_rx = Instant::now();
                if let Frame::Binary(b) = m {
                    // decode on the IO task; only the apply is deferred to pump()
                    let msg: ServerMsg = sh.cfg.codec.decode(&b).map_err(|e| e.to_string())?;
                    let live = matches!(msg, ServerMsg::Live { .. });
                    let reject = matches!(msg, ServerMsg::Reject { .. });
                    sh.inbox.lock().push(msg);
                    if sh.cfg.immediate { pump(sh); } else { notify_ui(sh); }
                    if live { was_live = true; }
                    if reject {
                        pump(sh);
                        return Ok(was_live);
                    }
                    flush_outgoing(sh, &mut tx).await?;
                } else if let Frame::Close = m {
                    return Ok(was_live);
                }
            }
            _ = sh.wake.notified() => { flush_outgoing(sh, &mut tx).await?; }
            _ = tick.tick() => {
                sh.core.lock().tick(now_ms());
                // heartbeat: the core pings every 15 s; two missed pongs (30 s of silence) kill the socket
                if last_rx.elapsed() > Duration::from_secs(35) { return Err("heartbeat timeout".into()); }
                if sh.cfg.immediate { pump(sh); }
                flush_outgoing(sh, &mut tx).await?;
            }
            _ = sh.net_changed.notified() => { return Ok(was_live); }
        }
        if sh.stop.load(Ordering::SeqCst) {
            return Ok(was_live);
        }
        if sh.core.lock().take_bootstrap_flag_peek() {
            return Ok(was_live);
        }
    }
}

async fn flush_outgoing(sh: &Shared, tx: &mut SocketTx) -> Result<(), String> {
    let out = sh.core.lock().poll_outgoing();
    for m in out {
        if let ClientMsg::Tx(t) = &m {
            let mut spans = sh.tx_spans.lock();
            let sp = spans.entry(t.tx_id).or_insert_with(|| {
                tracing::info_span!(
                    "sync.client.tx",
                    tx_id = %t.tx_id,
                    ops = t.ops.len(),
                    sync_id = tracing::field::Empty
                )
            });
            sp.in_scope(|| tracing::debug!("send"));
        }
        let f = sh.cfg.codec.encode(&m).map_err(|e| e.to_string())?;
        tx.send(f).await?;
    }
    Ok(())
}
