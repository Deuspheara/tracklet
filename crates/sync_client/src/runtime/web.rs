//! Browser IO of the sync runtime: tasks on the page's event loop, `setTimeout` timers, the
//! browser's WebSocket and persistence queued onto a local task.
//!
//! Owns: the same platform interface as `native.rs`. Not allowed: sync logic.
//! Invariant: nothing here blocks; there is one thread.
use crate::{LocalStore, PersistBatch};
use futures::channel::mpsc;
use futures::{SinkExt, StreamExt};
use gloo_net::websocket::{Message, futures::WebSocket};
use std::future::Future;
use std::time::Duration;
use web_time::Instant;

/// How often lazy loads are batched. Slower than native: every tick wakes the page.
pub const HOUSEKEEPING: Duration = Duration::from_millis(30);
/// Hidden tabs have their timers throttled to as little as once a minute, so only a longer gap
/// means the machine slept.
pub const SLEEP_GAP: Duration = Duration::from_secs(90);

pub fn spawn(f: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(f);
}

pub async fn sleep(d: Duration) {
    let ms = u32::try_from(d.as_millis()).unwrap_or(u32::MAX);
    gloo_timers::future::TimeoutFuture::new(ms).await;
}

/// A periodic timer whose `tick` can be dropped and awaited again without losing its schedule.
pub struct Ticker {
    period: Duration,
    next: Instant,
}

impl Ticker {
    pub fn new(period: Duration) -> Self {
        Ticker {
            period,
            next: Instant::now(),
        }
    }
    pub async fn tick(&mut self) {
        let now = Instant::now();
        if self.next > now {
            sleep(self.next - now).await;
        }
        self.next = Instant::now() + self.period;
    }
}

/// Fetch has no client-wide timeout; the browser applies its own.
pub fn http_client() -> reqwest::Client {
    reqwest::Client::new()
}

/// What the socket delivers.
pub enum Frame {
    Binary(Vec<u8>),
    Close,
    Other,
}

pub struct SocketTx(futures::stream::SplitSink<WebSocket, Message>);
pub struct SocketRx(futures::stream::SplitStream<WebSocket>);

/// Returns at once; the first `send` waits until the socket is open.
pub async fn connect(url: String) -> Result<(SocketTx, SocketRx), String> {
    let ws = WebSocket::open(&url).map_err(|e| format!("connect: {e}"))?;
    let (tx, rx) = ws.split();
    Ok((SocketTx(tx), SocketRx(rx)))
}

impl SocketTx {
    pub async fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.0
            .send(Message::Bytes(bytes))
            .await
            .map_err(|e| e.to_string())
    }
}

impl SocketRx {
    pub async fn next(&mut self) -> Option<Result<Frame, String>> {
        Some(match self.0.next().await? {
            Ok(Message::Bytes(b)) => Ok(Frame::Binary(b)),
            Ok(Message::Text(_)) => Ok(Frame::Other),
            Err(gloo_net::websocket::WebSocketError::ConnectionClose(_)) => Ok(Frame::Close),
            Err(e) => Err(e.to_string()),
        })
    }
}

/// Where batches to persist are queued.
pub struct PersistSender(mpsc::UnboundedSender<PersistBatch>);

impl PersistSender {
    pub fn send(&self, batch: PersistBatch) {
        let _ = self.0.unbounded_send(batch);
    }
}

/// Persist from a task of its own, batching what queued up meanwhile.
pub fn start_persist(mut store: Box<dyn LocalStore>) -> PersistSender {
    let (tx, mut rx) = mpsc::unbounded::<PersistBatch>();
    spawn(async move {
        while let Some(mut b) = rx.next().await {
            while let Ok(more) = rx.try_recv() {
                b.merge(more);
            }
            if let Err(e) = store.apply(b) {
                tracing::error!("persist failed: {e}");
            }
        }
    });
    PersistSender(tx)
}
