//! Rate limits of the endpoints that need no session: fixed windows counted in Postgres (shared
//! by all replicas, kept across restarts) per client address and per email address.
//!
//! Owns: `ClientIp`, `allow`, `email_bucket`. Table: `auth_throttle`.
//! Not allowed: limits of authenticated calls (see `ratelimit`).
use crate::{error::*, state::*};
use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{HeaderMap, StatusCode, request::Parts},
};
use std::convert::Infallible;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};

/// The address requests are counted against (`unknown` when the server cannot tell).
pub struct ClientIp(pub String);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = Infallible;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Infallible> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip());
        Ok(ClientIp(client_key(
            &parts.headers,
            peer,
            st.cfg.trusted_proxy_hops,
        )))
    }
}

/// With `hops` trusted proxies the client is the `hops`-th `X-Forwarded-For` entry from the
/// right (anything left of it was written by the client itself); otherwise the peer address.
fn client_key(headers: &HeaderMap, peer: Option<IpAddr>, hops: usize) -> String {
    let forwarded = (hops > 0)
        .then(|| {
            headers
                .get_all("x-forwarded-for")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|v| v.split(','))
                .map(str::trim)
                .collect::<Vec<_>>()
        })
        .and_then(|list| {
            list.len()
                .checked_sub(hops)
                .and_then(|at| list[at].parse::<IpAddr>().ok())
        });
    match forwarded.or(peer).map(|ip| ip.to_canonical()) {
        // One IPv6 host usually holds a whole /64.
        Some(IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{}/64", Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        Some(ip) => ip.to_string(),
        None => "unknown".into(),
    }
}

/// The bucket of an email address: hashed, so the table holds no addresses.
pub fn email_bucket(action: &str, email: &str) -> String {
    let hash: String = hash_token(email)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("{action}:email:{hash}")
}

/// Count one request against `bucket`; 429 once the window holds more than `max`.
pub async fn allow(st: &AppState, bucket: &str, max: u32) -> ApiResult<()> {
    allow_per(st, bucket, max, st.cfg.auth_limits.window_secs).await
}

/// `allow` over windows of `window_secs`. A bucket keeps to one window length.
pub async fn allow_per(st: &AppState, bucket: &str, max: u32, window_secs: u32) -> ApiResult<()> {
    let window = f64::from(window_secs);
    let r = sqlx::query!(
        r#"INSERT INTO auth_throttle (bucket, window_start, hits)
           VALUES ($1, date_bin(make_interval(secs => $2), now(), TIMESTAMPTZ '2000-01-01'), 1)
           ON CONFLICT (bucket, window_start) DO UPDATE SET hits = auth_throttle.hits + 1
           RETURNING hits,
               ceil(extract(epoch FROM window_start + make_interval(secs => $2) - now()))::bigint
                   AS "retry!""#,
        bucket,
        window
    )
    .fetch_one(&st.pg)
    .await?;
    if r.hits > max as i32 {
        let minutes = (r.retry.max(1) + 59) / 60;
        let unit = if minutes == 1 { "minute" } else { "minutes" };
        return Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            format!("too many attempts, try again in {minutes} {unit}"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(values: &[&str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in values {
            h.append("x-forwarded-for", v.parse().unwrap());
        }
        h
    }

    #[test]
    fn forwarded_headers_count_only_behind_a_trusted_proxy() {
        let peer = Some("10.0.0.9".parse().unwrap());
        let h = headers(&["6.6.6.6, 203.0.113.7"]);
        assert_eq!(client_key(&h, peer, 0), "10.0.0.9");
        assert_eq!(client_key(&h, peer, 1), "203.0.113.7");
        assert_eq!(client_key(&h, peer, 2), "6.6.6.6");
        // Fewer entries than proxies, or garbage: the peer.
        assert_eq!(client_key(&h, peer, 3), "10.0.0.9");
        assert_eq!(client_key(&headers(&["spoof"]), peer, 1), "10.0.0.9");
        assert_eq!(client_key(&headers(&[]), None, 1), "unknown");
    }

    #[test]
    fn ipv6_clients_share_their_network() {
        let a = Some("2001:db8:1:2:aaaa::1".parse().unwrap());
        let b = Some("2001:db8:1:2:bbbb::2".parse().unwrap());
        assert_eq!(
            client_key(&HeaderMap::new(), a, 0),
            client_key(&HeaderMap::new(), b, 0)
        );
        let mapped = Some("::ffff:192.0.2.1".parse().unwrap());
        assert_eq!(client_key(&HeaderMap::new(), mapped, 0), "192.0.2.1");
    }
}
