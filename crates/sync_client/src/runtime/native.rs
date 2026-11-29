//! Native IO of the sync runtime: tokio tasks and timers, `tokio-tungstenite` for the socket and a
//! dedicated thread for persistence.
//!
//! Owns: the platform interface `runtime` builds on (`web.rs` is its browser twin).
//! Not allowed: sync logic.
use crate::{LocalStore, PersistBatch};
use futures::{SinkExt, StreamExt};
use std::future::Future;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

/// How often lazy loads are batched and outbox-only changes persisted.
pub const HOUSEKEEPING: Duration = Duration::from_millis(8);
/// A gap this long between two housekeeping ticks means the machine slept.
pub const SLEEP_GAP: Duration = Duration::from_secs(5);

pub fn spawn(f: impl Future<Output = ()> + Send + 'static) {
    tokio::spawn(f);
}

pub async fn sleep(d: Duration) {
    tokio::time::sleep(d).await;
}

/// A periodic timer whose `tick` can be dropped and awaited again without losing its schedule.
pub struct Ticker(tokio::time::Interval);

impl Ticker {
    pub fn new(period: Duration) -> Self {
        Ticker(tokio::time::interval(period))
    }
    pub async fn tick(&mut self) {
        self.0.tick().await;
    }
}

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .expect("http client")
}

/// What the socket delivers.
pub enum Frame {
    Binary(Vec<u8>),
    Close,
    Other,
}

type Stream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

pub struct SocketTx(futures::stream::SplitSink<Stream, Message>);
pub struct SocketRx(futures::stream::SplitStream<Stream>);

pub async fn connect(url: String) -> Result<(SocketTx, SocketRx), String> {
    let (ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|e| format!("connect: {e}"))?;
    let (tx, rx) = ws.split();
    Ok((SocketTx(tx), SocketRx(rx)))
}

impl SocketTx {
    pub async fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.0
            .send(Message::Binary(bytes.into()))
            .await
            .map_err(|e| e.to_string())
    }
}

impl SocketRx {
    pub async fn next(&mut self) -> Option<Result<Frame, String>> {
        Some(match self.0.next().await? {
            Ok(Message::Binary(b)) => Ok(Frame::Binary(b.to_vec())),
            Ok(Message::Close(_)) => Ok(Frame::Close),
            Ok(_) => Ok(Frame::Other),
            Err(e) => Err(e.to_string()),
        })
    }
}

/// Where batches to persist are queued.
pub struct PersistSender(std::sync::mpsc::Sender<PersistBatch>);

impl PersistSender {
    pub fn send(&self, batch: PersistBatch) {
        let _ = self.0.send(batch);
    }
}

/// Persist on a thread of its own, so IO never blocks the caller.
pub fn start_persist(mut store: Box<dyn LocalStore>) -> PersistSender {
    let (tx, rx) = std::sync::mpsc::channel::<PersistBatch>();
    std::thread::Builder::new()
        .name("persist".into())
        .spawn(move || {
            while let Ok(mut b) = rx.recv() {
                while let Ok(more) = rx.try_recv() {
                    b.merge(more); // batch what queued up while the last write ran
                }
                if let Err(e) = store.apply(b) {
                    eprintln!("persist failed: {e}");
                }
            }
        })
        .expect("persist thread");
    PersistSender(tx)
}
