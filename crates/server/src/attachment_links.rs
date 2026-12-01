//! Signed attachment links that die with the token that asked for them.
//!
//! A link points at this server and carries the public id of the token it was issued to, an expiry
//! and an HMAC keyed by that token's stored hash (so every replica can check it without a shared
//! secret). It is an address, not a permission: each use looks the token up again and runs the
//! same access checks as the request that issued it, so revoking the token, signing out or losing
//! the team closes every link at once. Someone holding the token could sign links too, and gets
//! nothing the token does not already give.
//! Owns: `Link` (`sign`, `check`), `base_url`. Entry points: `attachments.rs`.
//! Not allowed: deciding who may read or write an attachment.
use crate::{error::*, state::*};
use axum::http::{HeaderMap, StatusCode, header::HOST};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use sha2::Sha256;
use sync_server::Scopes;
use uuid::Uuid;

/// The query parameters every signed link carries.
#[derive(Clone, Debug, Deserialize)]
pub struct Link {
    pub workspace: Uuid,
    /// Public id of the issuing token.
    pub via: Uuid,
    /// Unix seconds after which the link is dead whatever the token's state.
    pub expires: i64,
    pub sig: String,
}

fn mac(token_hash: &[u8], workspace: Uuid, expires: i64, subject: &str) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(token_hash).expect("HMAC takes any key length");
    m.update(format!("{workspace}\n{expires}\n{subject}").as_bytes());
    m
}

fn now(st: &AppState) -> i64 {
    st.engine.clock.now_ms() / 1000
}

fn dead() -> ApiError {
    ApiError(
        StatusCode::UNAUTHORIZED,
        "this link is no longer valid".into(),
    )
}

impl Link {
    /// The query string of a link allowing `a` to do `subject` (method and everything it binds)
    /// for `ttl` seconds.
    pub fn sign(st: &AppState, a: &Authed, workspace: Uuid, ttl: u64, subject: &str) -> String {
        let expires = now(st) + ttl as i64;
        let sig = mac(&a.token_hash, workspace, expires, subject)
            .finalize()
            .into_bytes();
        format!(
            "workspace={workspace}&via={}&expires={expires}&sig={}",
            a.token_id,
            URL_SAFE_NO_PAD.encode(sig)
        )
    }

    /// The caller behind this link, if it is unexpired, signs exactly `subject` and its token
    /// still exists. Access to the attachment is the caller's next check.
    pub async fn check(&self, st: &AppState, subject: &str) -> ApiResult<Authed> {
        if self.expires <= now(st) {
            return Err(dead());
        }
        let r = sqlx::query!(
            "SELECT token_hash, account_id, workspace_id, kind, scopes FROM api_tokens
             WHERE id = $1 AND (expires_at IS NULL OR expires_at > now())",
            self.via
        )
        .fetch_optional(&st.pg)
        .await?
        .ok_or_else(dead)?;
        let sig = URL_SAFE_NO_PAD.decode(&self.sig).map_err(|_| dead())?;
        mac(&r.token_hash, self.workspace, self.expires, subject)
            .verify_slice(&sig)
            .map_err(|_| dead())?;
        if !st.limiter.allow(&r.token_hash) {
            return Err(ApiError(
                StatusCode::TOO_MANY_REQUESTS,
                "rate limit exceeded".into(),
            ));
        }
        Ok(Authed {
            token_id: self.via,
            account_id: r.account_id,
            scopes: Scopes::parse(&r.scopes),
            token_hash: r.token_hash,
            workspace_lock: r.workspace_id,
            kind: r.kind,
            grant: None,
        })
    }
}

/// Where the caller reached this server, to build links it can follow: the public URL when the
/// request came through it, else the request's own host (a second server on another port, a LAN
/// address). Only ever returned to the caller who sent the headers.
pub fn base_url(headers: &HeaderMap, public_url: &str) -> String {
    let public = public_url.trim_end_matches('/');
    let Some(host) = headers.get(HOST).and_then(|h| h.to_str().ok()) else {
        return public.to_string();
    };
    let authority = public
        .split_once("://")
        .map_or(public, |(_, rest)| rest)
        .split('/')
        .next()
        .unwrap_or_default();
    if authority.eq_ignore_ascii_case(host) {
        return public.to_string();
    }
    let https = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("https"));
    format!("{}://{host}", if https { "https" } else { "http" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(k, v)| (k.parse().unwrap(), v.parse().unwrap()))
            .collect()
    }

    #[test]
    fn links_follow_the_address_the_caller_used() {
        let public = "https://tracklet.example.com/";
        let same = headers(&[("host", "tracklet.example.com")]);
        assert_eq!(base_url(&same, public), "https://tracklet.example.com");
        let local = headers(&[("host", "localhost:8090")]);
        assert_eq!(base_url(&local, public), "http://localhost:8090");
        let proxied = headers(&[("host", "other.test"), ("x-forwarded-proto", "https")]);
        assert_eq!(base_url(&proxied, public), "https://other.test");
        assert_eq!(
            base_url(&HeaderMap::new(), public),
            "https://tracklet.example.com"
        );
    }

    #[test]
    fn the_signature_binds_workspace_expiry_and_subject() {
        let (ws, key) = (Uuid::from_u128(1), [7u8; 32]);
        let sig = |w, e, s: &str| mac(&key, w, e, s).finalize().into_bytes();
        let base = sig(ws, 10, "GET a");
        assert_eq!(base, sig(ws, 10, "GET a"));
        assert_ne!(base, sig(Uuid::from_u128(2), 10, "GET a"));
        assert_ne!(base, sig(ws, 11, "GET a"));
        assert_ne!(base, sig(ws, 10, "GET b"));
    }
}
