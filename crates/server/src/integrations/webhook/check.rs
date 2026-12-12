//! The checks a delivery passes before anything in its body is believed.
//!
//! Owns: the headers, the bounded read and the signature.
//! Not allowed: touching a connection.
use crate::{error::*, state::*};
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, StatusCode, header};
use connectors::{ConnectorError, ConnectorEvent, Webhook};
use std::time::Duration;

const READ_TIMEOUT: Duration = Duration::from_secs(8);

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

fn large() -> ApiError {
    ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "the delivery is too large")
}

/// The rate limit per address, then what the headers alone prove, before a slot is taken and
/// the body read.
pub(super) fn headers(
    st: &AppState,
    hook: &dyn Webhook,
    address: &str,
    headers: &HeaderMap,
) -> ApiResult<()> {
    if !st.webhooks.allow_address(address, hook.shared_senders()) {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too many deliveries",
        ));
    }
    let json_body = text(headers, header::CONTENT_TYPE.as_str())
        .is_some_and(|t| t.split(';').next() == Some("application/json"));
    if !json_body {
        return Err(ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "set the webhook's content type to application/json",
        ));
    }
    if text(headers, hook.signature_header()).is_none() {
        let why = "the delivery is not signed";
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, why));
    }
    let header = |name: &str| text(headers, name).map(str::to_string);
    if let Err(e) = hook.precheck(&header) {
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, e.to_string()));
    }
    let declared =
        text(headers, header::CONTENT_LENGTH.as_str()).and_then(|l| l.parse::<usize>().ok());
    if declared.is_some_and(|l| l > crate::github::MAX_BODY) {
        return Err(large());
    }
    Ok(())
}

/// The body, bounded in size and time.
pub(super) async fn body(body: Body) -> ApiResult<Bytes> {
    tokio::time::timeout(
        READ_TIMEOUT,
        axum::body::to_bytes(body, crate::github::MAX_BODY),
    )
    .await
    .map_err(|_| {
        ApiError::new(
            StatusCode::REQUEST_TIMEOUT,
            "the delivery arrived too slowly",
        )
    })?
    .map_err(|_| large())
}

/// The signature over the exact bytes, and what the delivery is about.
pub(super) async fn signature(
    st: &AppState,
    hook: &dyn Webhook,
    headers: &HeaderMap,
    bytes: &[u8],
) -> ApiResult<ConnectorEvent> {
    let header = |name: &str| text(headers, name).map(str::to_string);
    match hook.verify_delivery(&header, bytes) {
        Ok(event) => Ok(event),
        Err(ConnectorError::Refused(why)) => {
            // A wrong secret, or a stranger: nothing in the body can be believed, so the
            // operator hears of it, and no connection is blamed.
            use crate::integrations::alerts;
            alerts::note(&st.pg, alerts::BAD_SIGNATURE).await?;
            Err(ApiError::new(StatusCode::UNAUTHORIZED, &why))
        }
        Err(e) => Err(ApiError::bad(e.to_string())),
    }
}
