//! UniFFI placeholder for the future native mobile clients. The core crates (`model`, `protocol`,
//! `sync_client`) have no GPUI or tokio dependency by default, so they can be wrapped as-is.
uniffi::setup_scaffolding!();

/// Compile-time hash of the entity schema; clients compare it with the server during the handshake.
#[uniffi::export]
pub fn schema_hash() -> u64 {
    model::SCHEMA_HASH
}

#[uniffi::export]
pub fn protocol_version() -> u32 {
    protocol::PROTOCOL_VERSION
}

/// A pure sync core instance, usable from Swift/Kotlin once IO is bound.
#[derive(uniffi::Object)]
pub struct Core {
    inner: std::sync::Mutex<sync_client::ClientCore>,
}

#[uniffi::export]
impl Core {
    #[uniffi::constructor]
    pub fn new(workspace: String, user: String) -> std::sync::Arc<Self> {
        let p = |s: &str| uuid_from(s);
        std::sync::Arc::new(Core {
            inner: std::sync::Mutex::new(sync_client::ClientCore::new(
                p(&workspace),
                p(&user),
                model::Uuid::now_v7(),
            )),
        })
    }
    pub fn cursor(&self) -> i64 {
        self.inner.lock().map(|c| c.cursor).unwrap_or(0)
    }
    pub fn pending(&self) -> u64 {
        self.inner
            .lock()
            .map(|c| c.pending_count() as u64)
            .unwrap_or(0)
    }
}

fn uuid_from(s: &str) -> model::Uuid {
    model::Uuid::parse_str(s).unwrap_or_else(|_| model::Uuid::new_v5(&model::NS, s.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniffi_smoke() {
        assert_eq!(schema_hash(), model::SCHEMA_HASH);
        assert_eq!(protocol_version(), protocol::PROTOCOL_VERSION);
        let c = Core::new("ws".into(), "me".into());
        assert_eq!((c.cursor(), c.pending()), (0, 0));
    }
}
