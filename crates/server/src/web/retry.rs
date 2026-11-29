//! Safe retries. A write that carries `Idempotency-Key` happens once, however often it is sent:
//! the ids of what it makes and the ids of its transactions come from the key, so a repeat is the
//! same change again, which the engine does not apply twice. The handler then reads the workspace
//! and answers as it did the first time.
//!
//! A key counts for one person in one workspace: another's use of the same key is another change.
//! Owns: `Retry`, the header.
use crate::error::*;
use axum::http::HeaderMap;
use uuid::Uuid;

pub const HEADER: &str = "idempotency-key";

/// Namespace of everything derived from a key.
const KEYS: Uuid = Uuid::from_u128(0x7c1e_52a4_9b3d_5f10_8a6e_2d4b_91c0_73aa);

/// The ids of one request.
pub struct Retry {
    /// Absent when the request names no key: it is then a change of its own.
    scope: Option<Uuid>,
    made: u32,
    written: u32,
}

impl Retry {
    pub fn read(headers: &HeaderMap, workspace: Uuid, user: Uuid) -> ApiResult<Retry> {
        let key = headers
            .get(HEADER)
            .map(|v| {
                v.to_str()
                    .ok()
                    .and_then(|v| Uuid::parse_str(v.trim()).ok())
                    .ok_or_else(|| ApiError::bad("Idempotency-Key must be a UUID"))
            })
            .transpose()?;
        let scope = key.map(|key| {
            let seed = [workspace, user, key].map(Uuid::into_bytes).concat();
            Uuid::new_v5(&KEYS, &seed)
        });
        Ok(Retry {
            scope,
            made: 0,
            written: 0,
        })
    }

    /// The id of the next thing the request makes.
    pub fn new_id(&mut self) -> Uuid {
        self.made += 1;
        self.derive("id", self.made)
    }

    /// The id of the request's next transaction.
    pub fn tx_id(&mut self) -> Uuid {
        self.written += 1;
        self.derive("tx", self.written)
    }

    fn derive(&self, what: &str, n: u32) -> Uuid {
        match self.scope {
            Some(scope) => Uuid::new_v5(&scope, format!("{what}:{n}").as_bytes()),
            None => Uuid::now_v7(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn read(key: Option<&str>, user: u128) -> ApiResult<Retry> {
        let mut headers = HeaderMap::new();
        if let Some(key) = key {
            headers.insert(HEADER, HeaderValue::from_str(key).unwrap());
        }
        Retry::read(&headers, Uuid::from_u128(1), Uuid::from_u128(user))
    }

    const KEY: &str = "0b6e0a52-3f4e-4c1a-9d2b-1f6a7c8d9e01";

    #[test]
    fn the_same_key_names_the_same_change() {
        let mut first = read(Some(KEY), 2).unwrap();
        let mut again = read(Some(KEY), 2).unwrap();
        let ids = [first.new_id(), first.new_id(), first.tx_id()];
        assert_eq!(ids, [again.new_id(), again.new_id(), again.tx_id()]);
        assert_ne!(ids[0], ids[1]);
        assert_ne!(ids[0], ids[2]);
    }

    #[test]
    fn another_person_or_no_key_is_another_change() {
        let mine = read(Some(KEY), 2).unwrap().tx_id();
        assert_ne!(mine, read(Some(KEY), 3).unwrap().tx_id());
        assert_ne!(
            read(None, 2).unwrap().tx_id(),
            read(None, 2).unwrap().tx_id()
        );
    }

    #[test]
    fn a_key_that_is_not_a_uuid_is_refused() {
        assert!(read(Some("twice"), 2).is_err());
    }
}
