//! One bus subscription per workspace per gateway instance, fanned out in memory to the
//! connected sockets (each session filters by its own groups). The hot path never touches
//! the database.
use bus::Bus;
use futures::StreamExt;
use parking_lot::Mutex;
use protocol::{Codec, Packet, Presence};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::broadcast;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub enum HubEvent {
    Packet(Arc<Packet>),
    Presence(Presence),
    /// An API token of this workspace was revoked (its public id).
    Revoked(Uuid),
}

pub struct Hub {
    bus: Arc<dyn Bus>,
    codec: Codec,
    channels: Mutex<HashMap<Uuid, broadcast::Sender<HubEvent>>>,
}

impl Hub {
    pub fn new(bus: Arc<dyn Bus>, codec: Codec) -> Arc<Hub> {
        Arc::new(Hub {
            bus,
            codec,
            channels: Mutex::new(HashMap::new()),
        })
    }

    pub fn connections(&self) -> usize {
        self.channels
            .lock()
            .values()
            .map(|s| s.receiver_count())
            .sum()
    }

    /// Subscribe to a workspace. The bus subscription is established before this returns,
    /// so no packet committed afterwards can be missed (catch-up covers the rest).
    pub async fn subscribe(
        self: &Arc<Self>,
        ws: Uuid,
    ) -> Result<broadcast::Receiver<HubEvent>, bus::BusError> {
        let existing = self.channels.lock().get(&ws).cloned();
        if let Some(tx) = existing {
            return Ok(tx.subscribe());
        }
        let mut packets = self.bus.subscribe(&bus::workspace_subject(ws)).await?;
        let mut presence = self.bus.subscribe(&bus::presence_subject(ws)).await?;
        let mut revoked = self.bus.subscribe(&bus::revoked_subject(ws)).await?;
        let (tx, rx) = broadcast::channel(8192);
        {
            let mut g = self.channels.lock();
            if let Some(other) = g.get(&ws) {
                return Ok(other.subscribe()); // lost a race; drop our duplicate subscription
            }
            g.insert(ws, tx.clone());
        }
        let hub = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    Some(bytes) = packets.next() => {
                        match hub.codec.decode::<Packet>(&bytes) {
                            Ok(p) => { let _ = tx.send(HubEvent::Packet(Arc::new(p))); }
                            Err(e) => tracing::warn!(error = %e, "undecodable packet on bus"),
                        }
                    }
                    Some(bytes) = presence.next() => {
                        if let Ok(p) = hub.codec.decode::<Presence>(&bytes) { let _ = tx.send(HubEvent::Presence(p)); }
                    }
                    Some(bytes) = revoked.next() => {
                        if let Ok(id) = Uuid::from_slice(&bytes) { let _ = tx.send(HubEvent::Revoked(id)); }
                    }
                    else => break,
                }
                if tx.receiver_count() == 0 {
                    // Last socket left: stop listening (a new subscriber re-creates the entry).
                    let mut g = hub.channels.lock();
                    if g.get(&ws).is_some_and(|s| s.receiver_count() == 0) {
                        g.remove(&ws);
                        break;
                    }
                }
            }
        });
        Ok(rx)
    }

    /// Tell every replica that token `id` of workspace `ws` no longer exists.
    pub async fn publish_revoked(&self, ws: Uuid, id: Uuid) {
        if let Err(e) = self
            .bus
            .publish(&bus::revoked_subject(ws), id.as_bytes().to_vec())
            .await
        {
            // Sockets notice on their next frame or idle tick anyway.
            tracing::warn!(error = %e, "revocation publish failed");
        }
    }

    pub async fn publish_presence(&self, ws: Uuid, p: &Presence) {
        if let Ok(b) = self.codec.encode(p) {
            let _ = self.bus.publish(&bus::presence_subject(ws), b).await;
        }
    }
}
