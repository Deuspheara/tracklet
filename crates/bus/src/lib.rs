//! Fan-out bus abstraction. Hot-path fan-out goes through NATS, never Postgres
//! LISTEN/NOTIFY (global commit lock; see ADR 0002).
use async_trait::async_trait;
use futures::{Stream, StreamExt};
use parking_lot::Mutex;
use std::{collections::HashMap, pin::Pin, sync::Arc};

pub type BusStream = Pin<Box<dyn Stream<Item = Vec<u8>> + Send>>;

#[derive(Debug, thiserror::Error)]
pub enum BusError {
    #[error("bus: {0}")]
    Other(String),
}

#[async_trait]
pub trait Bus: Send + Sync + 'static {
    async fn publish(&self, subject: &str, payload: Vec<u8>) -> Result<(), BusError>;
    async fn subscribe(&self, subject: &str) -> Result<BusStream, BusError>;
    /// Wait until published messages have left this process (before it exits).
    async fn flush(&self) {}
}

pub fn workspace_subject(ws: impl std::fmt::Display) -> String {
    format!("ws.{ws}")
}
/// Ephemeral presence subject (NATS core only, never persisted).
pub fn presence_subject(ws: impl std::fmt::Display) -> String {
    format!("presence.{ws}")
}

/// Revoked API tokens of a workspace (payload: the token's public id, 16 bytes). Gateways close the
/// matching sockets; delivery is best effort, so they also re-check the database (see server).
pub fn revoked_subject(ws: impl std::fmt::Display) -> String {
    format!("revoked.{ws}")
}

/// In-process bus for tests and single-node dev. Lossy under lag like NATS core.
#[derive(Clone, Default)]
pub struct MemoryBus {
    subjects: Arc<Mutex<HashMap<String, tokio::sync::broadcast::Sender<Vec<u8>>>>>,
}

impl MemoryBus {
    pub fn new() -> Self {
        Self::default()
    }
    fn sender(&self, subject: &str) -> tokio::sync::broadcast::Sender<Vec<u8>> {
        self.subjects
            .lock()
            .entry(subject.to_string())
            .or_insert_with(|| tokio::sync::broadcast::channel(4096).0)
            .clone()
    }
}

#[async_trait]
impl Bus for MemoryBus {
    async fn publish(&self, subject: &str, payload: Vec<u8>) -> Result<(), BusError> {
        let _ = self.sender(subject).send(payload); // no receivers is fine
        Ok(())
    }
    async fn subscribe(&self, subject: &str) -> Result<BusStream, BusError> {
        let rx = self.sender(subject).subscribe();
        Ok(Box::pin(
            tokio_stream::wrappers::BroadcastStream::new(rx).filter_map(|r| async move { r.ok() }),
        ))
    }
}

/// Discards publishes (seeding without live clients).
#[derive(Clone, Default)]
pub struct NullBus;
#[async_trait]
impl Bus for NullBus {
    async fn publish(&self, _: &str, _: Vec<u8>) -> Result<(), BusError> {
        Ok(())
    }
    async fn subscribe(&self, _: &str) -> Result<BusStream, BusError> {
        Ok(Box::pin(futures::stream::empty()))
    }
}

/// NATS core publish/subscribe. JetStream is enabled on the server for later durable use,
/// but gap repair makes core NATS sufficient for delivery guarantees.
#[derive(Clone)]
pub struct NatsBus {
    client: async_nats::Client,
}

impl NatsBus {
    pub async fn connect(url: &str) -> Result<Self, BusError> {
        let client = async_nats::connect(url)
            .await
            .map_err(|e| BusError::Other(e.to_string()))?;
        Ok(NatsBus { client })
    }
}

#[async_trait]
impl Bus for NatsBus {
    async fn publish(&self, subject: &str, payload: Vec<u8>) -> Result<(), BusError> {
        self.client
            .publish(subject.to_string(), payload.into())
            .await
            .map_err(|e| BusError::Other(e.to_string()))
    }
    async fn subscribe(&self, subject: &str) -> Result<BusStream, BusError> {
        let sub = self
            .client
            .subscribe(subject.to_string())
            .await
            .map_err(|e| BusError::Other(e.to_string()))?;
        Ok(Box::pin(sub.map(|m| m.payload.to_vec())))
    }
    async fn flush(&self) {
        // Best effort, like every publish: gap repair covers a lost message.
        let _ = self.client.flush().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn memory_bus_fans_out() {
        let b = MemoryBus::new();
        let mut a = b.subscribe("x").await.unwrap();
        let mut c = b.subscribe("x").await.unwrap();
        b.publish("x", b"hi".to_vec()).await.unwrap();
        assert_eq!(a.next().await.unwrap(), b"hi");
        assert_eq!(c.next().await.unwrap(), b"hi");
        b.publish("y", b"no".to_vec()).await.unwrap();
    }
}
