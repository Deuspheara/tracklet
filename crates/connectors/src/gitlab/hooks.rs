//! GitLab's webhooks: one Tracklet hook per project and connection, with two secrets derived
//! apart from the server's key, the connection and the project (ADR 0031). The token GitLab sends
//! back in `X-Gitlab-Token` names its connection and project; the signing token signs each
//! delivery (`webhook-signature`, GitLab 19 and later), which is required unless the server takes
//! unsigned hooks. A hook of an earlier connection never verifies again: the connection's id is new
//! at every connect.
//!
//! Owns: `hook_token`, `signing_key`, `verify`, `watch_projects`, `unwatch_all`.
//! Not allowed: reading anything of a body before its token is checked.
use super::GitLab;
use crate::*;
use aws_lc_rs::constant_time::verify_slices_are_equal;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use reqwest::Method;
use serde_json::{Value, json};
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};

const TOKEN_LABEL: &str = "tracklet/gitlab-hook-token/v1";
const SIGNING_LABEL: &str = "tracklet/gitlab-hook-signing/v1";
/// A signed delivery may be this old, and this far ahead of the server's clock.
const OLDEST_SECS: i64 = 5 * 60;
const AHEAD_SECS: i64 = 60;

pub(crate) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// `YYYY-MM-DDTHH:MM:SSZ` of unix seconds.
pub(crate) fn rfc3339(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// An HMAC of length-prefixed parts, so no two lists of parts meet.
fn derive(key: &str, label: &str, parts: &[&str]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC takes any key");
    for part in std::iter::once(label).chain(parts.iter().copied()) {
        mac.update(&(part.len() as u32).to_be_bytes());
        mac.update(part.as_bytes());
    }
    mac.finalize().into_bytes().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether `s` is written like a uuid (what Tracklet's connection ids are).
pub(crate) fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// The token of the hook of connection `local` on `project`: `v1.<local>.<project>.<hex>`.
pub fn hook_token(key: &str, local: &str, project: u64) -> String {
    let p = project.to_string();
    format!(
        "v1.{local}.{p}.{}",
        hex(&derive(key, TOKEN_LABEL, &[local, &p]))
    )
}

/// The raw signing key of that hook (GitLab is given it as `whsec_<base64>`).
pub fn signing_key(key: &str, local: &str, project: u64) -> [u8; 32] {
    derive(key, SIGNING_LABEL, &[local, &project.to_string()])
}

/// The connection and project a token claims, when it is written right.
fn claims(token: &str) -> Option<(&str, u64)> {
    let mut parts = token.split('.');
    let (v, local, project, mac) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let digits =
        !project.is_empty() && project.len() <= 20 && project.bytes().all(|b| b.is_ascii_digit());
    if parts.next().is_some() || v != "v1" || !is_uuid(local) || !digits || mac.len() != 64 {
        return None;
    }
    Some((local, project.parse().ok()?))
}

/// Whether one of the space-separated `v1,<base64>` signatures is `id.timestamp.body` signed.
fn signed(key: &[u8; 32], id: &str, at: &str, body: &[u8], header: &str) -> bool {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes any key");
    mac.update(id.as_bytes());
    mac.update(b".");
    mac.update(at.as_bytes());
    mac.update(b".");
    mac.update(body);
    let expected = mac.finalize().into_bytes();
    header.split(' ').take(8).any(|entry| {
        entry
            .strip_prefix("v1,")
            .and_then(|b64| STANDARD.decode(b64).ok())
            .is_some_and(|sent| verify_slices_are_equal(&sent, &expected).is_ok())
    })
}

/// The connection and project a delivery's token names, checked: what may be learnt before its
/// body is read.
pub(crate) fn precheck(s: &super::Settings, header: &dyn Fn(&str) -> Option<String>) -> Result<()> {
    let wrong = || ConnectorError::Refused("the delivery's secret does not match".into());
    let token = header("x-gitlab-token").ok_or_else(wrong)?;
    let (local, project) = claims(&token).ok_or_else(wrong)?;
    let expected = hook_token(s.hook_key.expose(), local, project);
    verify_slices_are_equal(token.as_bytes(), expected.as_bytes()).map_err(|_| wrong())
}

/// Check a delivery: its token, then (unless the server takes unsigned hooks) its signature and
/// time; only then is the body read, for its kind and to check it is about the token's project.
pub(crate) fn verify(
    s: &super::Settings,
    header: &dyn Fn(&str) -> Option<String>,
    body: &[u8],
    now: i64,
) -> Result<ConnectorEvent> {
    let wrong = || ConnectorError::Refused("the delivery's secret does not match".into());
    let token = header("x-gitlab-token").ok_or_else(wrong)?;
    let (local, project) = claims(&token).ok_or_else(wrong)?;
    let expected = hook_token(s.hook_key.expose(), local, project);
    verify_slices_are_equal(token.as_bytes(), expected.as_bytes()).map_err(|_| wrong())?;
    let signature = header("webhook-signature");
    if signature.is_some() || !s.unsigned_hooks {
        let signature = signature.ok_or_else(wrong)?;
        let id = header("webhook-id")
            .filter(|i| !i.is_empty() && i.len() <= 200)
            .ok_or_else(wrong)?;
        let at = header("webhook-timestamp").ok_or_else(wrong)?;
        let when: i64 = at
            .parse()
            .ok()
            .filter(|_| at.len() <= 12 && at.bytes().all(|b| b.is_ascii_digit()))
            .ok_or_else(wrong)?;
        if when < now - OLDEST_SECS || when > now + AHEAD_SECS {
            return Err(ConnectorError::Refused("the delivery is too old".into()));
        }
        let key = signing_key(s.hook_key.expose(), local, project);
        if !signed(&key, &id, &at, body, &signature) {
            return Err(wrong());
        }
    }
    let kind = match header("x-gitlab-event").as_deref() {
        Some("Merge Request Hook") => "merge_request",
        Some("Push Hook") => "push",
        _ => "other",
    };
    let payload: Value = serde_json::from_slice(body)
        .map_err(|_| ConnectorError::Invalid("the delivery is not JSON".into()))?;
    let about = payload["project"]["id"]
        .as_u64()
        .or_else(|| payload["project_id"].as_u64());
    if about.is_some_and(|p| p != project) {
        return Err(ConnectorError::Refused(
            "the delivery is about another project".into(),
        ));
    }
    Ok(ConnectorEvent {
        kind: kind.into(),
        action: payload["object_attributes"]["action"]
            .as_str()
            .map(|a| a.chars().take(60).collect()),
        external_id: None,
        local_id: Some(local.to_string()),
    })
}

/// Whether `url` is a Tracklet hook of this server, and of which connection.
fn tracklet_hook<'a>(hook_url: &str, url: &'a str) -> Option<&'a str> {
    url.strip_prefix(hook_url)?.strip_prefix("?c=")
}

impl GitLab {
    fn hook_address(&self, local: &str) -> String {
        format!("{}?c={local}", self.settings.hook_url)
    }

    async fn hooks_of(&self, c: &ConnectionRef, project: u64) -> Result<Vec<Value>> {
        let answer = self
            .as_connection(c, || {
                self.api(Method::GET, &format!("/projects/{project}/hooks"))
                    .query(&[("per_page", "100")])
            })
            .await?;
        match answer.json()? {
            Value::Array(items) => Ok(items),
            _ => Err(ConnectorError::Invalid("GitLab did not send a list".into())),
        }
    }

    async fn remove_hook(&self, c: &ConnectionRef, project: u64, hook: u64) -> Result<()> {
        let removed = self
            .as_connection(c, || {
                self.api(Method::DELETE, &format!("/projects/{project}/hooks/{hook}"))
            })
            .await;
        match removed {
            Ok(_) | Err(ConnectorError::NotFound) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// One working hook of this connection on `project`: its duplicates and a disabled one are
    /// removed. Hooks of other connections (other workspaces may watch the same project) are left
    /// alone; one of a connection that is gone is answered `410` and GitLab turns it off.
    async fn watch_project(&self, c: &ConnectionRef, local: &str, project: u64) -> Result<()> {
        let mut kept = false;
        for hook in self.hooks_of(c, project).await? {
            let (Some(url), Some(id)) = (hook["url"].as_str(), hook["id"].as_u64()) else {
                continue;
            };
            if tracklet_hook(&self.settings.hook_url, url) != Some(local) {
                continue;
            }
            let disabled = hook["alert_status"]
                .as_str()
                .is_some_and(|s| s != "executable")
                || !hook["disabled_until"].is_null();
            if !kept && !disabled {
                kept = true;
                continue;
            }
            self.remove_hook(c, project, id).await?;
        }
        if kept {
            return Ok(());
        }
        let key = self.settings.hook_key.expose();
        let signing = format!(
            "whsec_{}",
            STANDARD.encode(signing_key(key, local, project))
        );
        let body = json!({
            "url": self.hook_address(local),
            "name": "Tracklet",
            "token": hook_token(key, local, project),
            "signing_token": signing,
            "merge_requests_events": true,
            "push_events": true,
            "enable_ssl_verification": true,
        });
        self.as_connection(c, || {
            self.api(Method::POST, &format!("/projects/{project}/hooks"))
                .json(&body)
        })
        .await?;
        Ok(())
    }

    /// Every project of `streams` gets its hook; a project that refuses is skipped.
    pub(crate) async fn watch_projects(&self, c: &ConnectionRef, streams: &[Stream]) -> Result<()> {
        let local = self.local_of(c)?.to_string();
        if self.personal(c).await? {
            // A read-only token adds no hook: its merge requests are read on each reconciliation.
            return Ok(());
        }
        for stream in streams {
            let done = match self.project_id(c, stream).await {
                Ok(project) => self.watch_project(c, &local, project).await,
                Err(e) => Err(e),
            };
            match done {
                Ok(()) | Err(ConnectorError::NotFound) => {}
                Err(ConnectorError::Invalid(why)) => {
                    tracing::warn!(project = %stream.0, %why, "GitLab hook not set");
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Remove this connection's hooks from every project it maintains.
    pub(crate) async fn unwatch_all(&self, c: &ConnectionRef) -> Result<()> {
        let local = self.local_of(c)?.to_string();
        match self.personal(c).await {
            Ok(true) | Err(ConnectorError::Revoked | ConnectorError::NotFound) => return Ok(()),
            Ok(false) => {}
            Err(e) => return Err(e),
        }
        let streams = match self.projects(c).await {
            Ok(s) => s,
            Err(ConnectorError::Revoked) => return Ok(()),
            Err(e) => return Err(e),
        };
        for stream in &streams {
            let project = self.project_id(c, stream).await?;
            let hooks = match self.hooks_of(c, project).await {
                Ok(h) => h,
                Err(ConnectorError::NotFound) => continue,
                Err(e) => return Err(e),
            };
            for hook in hooks {
                let ours = hook["url"]
                    .as_str()
                    .and_then(|u| tracklet_hook(&self.settings.hook_url, u))
                    == Some(local.as_str());
                if let (true, Some(id)) = (ours, hook["id"].as_u64()) {
                    self.remove_hook(c, project, id).await?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL: &str = "0190f5c2-1111-7aaa-8bbb-000000000001";

    fn settings(unsigned: bool) -> super::super::Settings {
        super::super::Settings {
            url: "https://gitlab.example".into(),
            client_id: "id".into(),
            client_secret: Secret::new("s"),
            callback: "https://t.example/cb".into(),
            hook_url: "https://t.example/webhooks/connectors/gitlab".into(),
            hook_key: Secret::new("server-key"),
            unsigned_hooks: unsigned,
            token_url: None,
        }
    }

    fn sign(local: &str, project: u64, id: &str, at: i64, body: &[u8]) -> String {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&signing_key("server-key", local, project)).unwrap();
        mac.update(format!("{id}.{at}.").as_bytes());
        mac.update(body);
        format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
    }

    fn headers(pairs: Vec<(&'static str, String)>) -> impl Fn(&str) -> Option<String> {
        move |name: &str| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn a_delivery_verifies_only_with_both_secrets_of_its_project() {
        let body = br#"{"object_kind":"merge_request","project":{"id":7},"object_attributes":{"action":"open"}}"#;
        let token = hook_token("server-key", LOCAL, 7);
        let now = 1_800_000_000;
        let good = |token: String, sig: String, at: i64| {
            headers(vec![
                ("x-gitlab-token", token),
                ("x-gitlab-event", "Merge Request Hook".into()),
                ("webhook-id", "msg_1".into()),
                ("webhook-timestamp", at.to_string()),
                ("webhook-signature", sig),
            ])
        };
        let s = settings(false);
        let event = verify(
            &s,
            &good(token.clone(), sign(LOCAL, 7, "msg_1", now, body), now),
            body,
            now,
        )
        .unwrap();
        assert_eq!(event.local_id.as_deref(), Some(LOCAL));
        assert_eq!(event.kind, "merge_request");
        assert_eq!(event.action.as_deref(), Some("open"));
        // The other secret, another project, an old or early time, no signature, a changed body.
        let refused = |h: &dyn Fn(&str) -> Option<String>, b: &[u8]| {
            assert!(matches!(
                verify(&s, h, b, now),
                Err(ConnectorError::Refused(_))
            ));
        };
        refused(
            &good(
                hook_token("server-key", LOCAL, 8),
                sign(LOCAL, 8, "msg_1", now, body),
                now,
            ),
            body,
        );
        refused(
            &good(
                token.clone(),
                sign(LOCAL, 7, "msg_1", now - 400, body),
                now - 400,
            ),
            body,
        );
        refused(
            &good(
                token.clone(),
                sign(LOCAL, 7, "msg_1", now + 120, body),
                now + 120,
            ),
            body,
        );
        refused(&headers(vec![("x-gitlab-token", token.clone())]), body);
        let changed = br#"{"object_kind":"merge_request","project":{"id":7},"x":1}"#;
        refused(
            &good(token.clone(), sign(LOCAL, 7, "msg_1", now, body), now),
            changed,
        );
        refused(&good("v1.x.7.00".into(), String::new(), now), body);
        // Signed with the token's value as the key: the secrets are apart.
        let mut mac = Hmac::<Sha256>::new_from_slice(token.as_bytes()).unwrap();
        mac.update(format!("msg_1.{now}.").as_bytes());
        mac.update(body);
        let forged = format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()));
        refused(&good(token.clone(), forged, now), body);
        // Another project's body under this project's secrets.
        let other = br#"{"project":{"id":9}}"#;
        refused(
            &good(token.clone(), sign(LOCAL, 7, "msg_1", now, other), now),
            other,
        );
        // A server that takes unsigned hooks still needs the token.
        let lax = settings(true);
        assert!(verify(&lax, &headers(vec![("x-gitlab-token", token)]), body, now).is_ok());
        assert!(verify(&lax, &headers(vec![]), body, now).is_err());
    }

    #[test]
    fn secrets_differ_per_connection_and_project() {
        let other = "0190f5c2-1111-7aaa-8bbb-000000000002";
        assert_ne!(hook_token("k", LOCAL, 1), hook_token("k", other, 1));
        assert_ne!(hook_token("k", LOCAL, 1), hook_token("k", LOCAL, 11));
        assert_ne!(
            signing_key("k", LOCAL, 1),
            derive("k", TOKEN_LABEL, &[LOCAL, "1"])
        );
        assert_eq!(claims(&hook_token("k", LOCAL, 12)), Some((LOCAL, 12)));
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_709_208_000), "2024-02-29T12:00:00Z");
    }
}
