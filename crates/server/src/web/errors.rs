//! Error reports of the browser app (the Sentry plan, section 1).
//!
//! `GET /error-reporting` tells the page where to report (`SENTRY_WEB_DSN`), so that no DSN is
//! built into the bundle; without one the page loads no reporter at all. The page sends its
//! reports to `POST /errors` (Sentry's "tunnel"), which passes them on to that one project only:
//! the page's security policy stays `connect-src 'self'`, and Sentry sees this server's address
//! instead of the visitor's. No session is needed, so the sign-in page reports too; reports are
//! counted per client address, and only error events pass (no attachments, replays or
//! sessions). What a report may hold is the page's business
//! (`apps/web/src/features/error-reporting`); this end only refuses what is not for the project.
//! Owns: those two routes.
use super::session::FromApp;
use crate::config::WebDsn;
use crate::throttle::{self, ClientIp};
use crate::{error::*, state::*};
use axum::{
    Json,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, HeaderName, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// The largest report passed on. Reports carry no attachments; a deep stack is a few kilobytes.
const MAX_BYTES: usize = 100 * 1024;
/// Reports accepted from one address in an hour. The page itself sends at most ten of a kind.
const PER_HOUR: u32 = 60;
/// What Sentry says of its own limits, passed back so the page waits.
const RATE_HEADERS: [&str; 2] = ["x-sentry-rate-limits", "retry-after"];

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(error_reporting))
        // Spoken to by Sentry's SDK, not by the generated client.
        .route("/errors", post(tunnel))
}

#[derive(Serialize, ToSchema)]
pub struct ErrorReporting {
    /// The Sentry DSN to report to; absent: report nothing.
    pub dsn: Option<String>,
    /// The environment reports are filed under (`production` on the production server).
    pub environment: String,
}

/// Where the page reports its errors, if anywhere.
#[utoipa::path(get, path = "/error-reporting", operation_id = "errorReporting",
    responses((status = 200, body = ErrorReporting)))]
async fn error_reporting(State(st): State<AppState>) -> Json<ErrorReporting> {
    Json(ErrorReporting {
        dsn: st.cfg.web_dsn.as_ref().map(|d| d.dsn.clone()),
        environment: st.cfg.sentry_environment.clone(),
    })
}

/// The first line of an envelope.
#[derive(Deserialize)]
struct EnvelopeHeader {
    dsn: Option<String>,
}

/// The line before each item of an envelope.
#[derive(Deserialize)]
struct ItemHeader {
    #[serde(rename = "type")]
    kind: String,
    /// The payload's size in bytes; without it the payload ends at the next newline.
    length: Option<usize>,
}

/// Pass one report (a Sentry envelope) on to the web project.
async fn tunnel(
    State(st): State<AppState>,
    _: FromApp,
    ClientIp(ip): ClientIp,
    body: Body,
) -> ApiResult<Response> {
    let Some(project) = st.cfg.web_dsn.as_ref() else {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            "error reporting is off".into(),
        ));
    };
    let body = axum::body::to_bytes(body, MAX_BYTES)
        .await
        .map_err(|_| ApiError(StatusCode::PAYLOAD_TOO_LARGE, "report too large".into()))?;
    if !for_project(&body, project) {
        return Err(ApiError::bad("not a report for this server's project"));
    }
    if !only_events(&body) {
        return Err(ApiError::bad("only error events are passed on"));
    }
    throttle::allow_per(&st, &format!("errors:ip:{ip}"), PER_HOUR, 3600).await?;
    let sent = st
        .http
        .post(&project.envelope_url)
        .header(header::CONTENT_TYPE, "application/x-sentry-envelope")
        .timeout(Duration::from_secs(10))
        .body(body)
        .send()
        .await;
    let answer = match sent {
        Ok(r) if r.status().is_success() => StatusCode::OK,
        Ok(r) if r.status() == StatusCode::TOO_MANY_REQUESTS => {
            return Ok((StatusCode::TOO_MANY_REQUESTS, limits(r.headers())).into_response());
        }
        Ok(r) => {
            tracing::warn!(status = %r.status(), "Sentry refused a report of the web app");
            StatusCode::BAD_GATEWAY
        }
        Err(e) => {
            tracing::warn!(error = %e, "Sentry could not be reached with a report of the web app");
            StatusCode::BAD_GATEWAY
        }
    };
    Ok(answer.into_response())
}

/// Whether the envelope names this server's project: its header's DSN, read the way the
/// server's own is, must give the same address.
fn for_project(body: &Bytes, project: &WebDsn) -> bool {
    let first = body.split(|b| *b == b'\n').next().unwrap_or_default();
    serde_json::from_slice::<EnvelopeHeader>(first)
        .ok()
        .and_then(|h| h.dsn)
        .and_then(|dsn| WebDsn::parse(&dsn).ok())
        .is_some_and(|dsn| dsn.envelope_url == project.envelope_url)
}

/// Whether the envelope holds error events and nothing else: the page sends no attachments,
/// replays, sessions or feedback, so the tunnel passes none on for anyone holding the DSN.
fn only_events(body: &[u8]) -> bool {
    let Some(start) = body.iter().position(|b| *b == b'\n') else {
        return false;
    };
    let mut rest = &body[start + 1..];
    let mut items = 0;
    loop {
        // Blank lines between items, and the newline that may end the envelope.
        while let Some(after) = rest.strip_prefix(b"\n") {
            rest = after;
        }
        if rest.is_empty() {
            return items > 0;
        }
        let end = rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
        let Ok(header) = serde_json::from_slice::<ItemHeader>(&rest[..end]) else {
            return false;
        };
        if header.kind != "event" {
            return false;
        }
        rest = rest.get(end + 1..).unwrap_or_default();
        let size = header
            .length
            .unwrap_or_else(|| rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len()));
        let Some(after) = rest.get(size..) else {
            return false;
        };
        rest = after;
        items += 1;
    }
}

/// Sentry's rate-limit headers, to pass back.
fn limits(from: &HeaderMap) -> HeaderMap {
    let mut out = HeaderMap::new();
    for name in RATE_HEADERS {
        if let Some(value) = from.get(name) {
            out.insert(HeaderName::from_static(name), value.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_envelopes_for_the_project_pass() {
        let project = WebDsn::parse("https://key@o1.ingest.de.sentry.io/42").unwrap();
        let envelope =
            |header: &str| Bytes::from(format!("{header}\n{{\"type\":\"event\"}}\n{{}}"));
        assert!(for_project(
            &envelope(r#"{"dsn":"https://key@o1.ingest.de.sentry.io/42","event_id":"x"}"#),
            &project
        ));
        for other in [
            r#"{"dsn":"https://key@o1.ingest.de.sentry.io/43"}"#,
            r#"{"dsn":"https://other@o1.ingest.de.sentry.io/42"}"#,
            r#"{"dsn":"https://key@evil.example/42"}"#,
            r#"{"event_id":"x"}"#,
            "not json",
            "",
        ] {
            assert!(!for_project(&envelope(other), &project), "{other}");
        }
    }

    /// A report of the browser app as `@sentry/react` 11.14 sends it, already cleaned.
    const SDK_ENVELOPE: &str = r#"{"event_id":"95933f4cd9c74e1385c33c373a783991","sent_at":"2026-12-03T23:55:52.041Z","sdk":{"name":"sentry.javascript.react","version":"11.14.0"},"dsn":"http://publickey@127.0.0.1:9/42"}
{"type":"event"}
{"event_id":"95933f4cd9c74e1385c33c373a783991","timestamp":1796342152.039,"platform":"javascript","level":"error","release":"tracklet-web@0.2.0-beta.2+1796338368","environment":"e2e","sdk":{"integrations":["GlobalHandlers","BrowserApiErrors","LinkedErrors","Dedupe"],"name":"sentry.javascript.react","version":"11.14.0","packages":[{"name":"npm:@sentry/react","version":"11.14.0"}],"settings":{"infer_ip":"never"}},"transaction":"/$slug/issue/$identifier","request":{"url":"http://127.0.0.1:4473/$slug/issue/$identifier"},"contexts":{"browser":{"name":"Chrome","version":"159"},"os":{"name":"Windows"}},"breadcrumbs":[],"exception":{"values":[{"type":"TypeError","value":"Lost \"[text]\" of [email], key [token]","mechanism":{"type":"auto.browser.browserapierrors.setTimeout","handled":false},"stacktrace":{"frames":[{"filename":"http://127.0.0.1:4473/assets/sentry-C2TNeVjl.js","function":"r","lineno":2,"colno":72396,"in_app":true},{"filename":"","function":"eval","lineno":370,"colno":30,"in_app":true}]}}]}}"#;

    #[test]
    fn only_error_events_pass() {
        let head = r#"{"dsn":"https://key@o1.ingest.de.sentry.io/42"}"#;
        for kept in [
            format!("{head}\n{{\"type\":\"event\"}}\n{{\"message\":\"x\"}}\n"),
            format!("{head}\n{{\"type\":\"event\",\"length\":5}}\n{{\"a\"}}"),
            format!("{head}\n{{\"type\":\"event\"}}\n{{}}\n{{\"type\":\"event\"}}\n{{}}"),
        ] {
            assert!(only_events(kept.as_bytes()), "{kept}");
        }
        // As the page's SDK sends one (`e2e/error-reporting.spec.ts`).
        assert!(only_events(SDK_ENVELOPE.as_bytes()));
        for refused in [
            format!("{head}\n"),
            format!("{head}\n{{\"type\":\"attachment\",\"length\":3}}\nabc"),
            format!("{head}\n{{\"type\":\"event\"}}\n{{}}\n{{\"type\":\"replay_event\"}}\n{{}}"),
            format!("{head}\n{{\"type\":\"event\",\"length\":99}}\n{{}}"),
            format!("{head}\nnot json\n{{}}"),
            head.to_string(),
        ] {
            assert!(!only_events(refused.as_bytes()), "{refused}");
        }
    }
}
