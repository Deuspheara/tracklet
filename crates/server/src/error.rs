//! The errors the server answers with, and the one place that turns a service error into HTTP.
//!
//! Owns: `ApiError` (`{"error": message}`), `plain_refusal`, the conversions from service errors.
//! Not allowed: a business rule. The token endpoints answer in their own shape (`oauth`).

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

use crate::ai::calls::CallError;
use crate::ai::settings::SaveError;

#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);

impl ApiError {
    pub fn new(status: StatusCode, msg: impl Into<String>) -> Self {
        ApiError(status, msg.into())
    }
    pub fn bad(msg: impl Into<String>) -> Self {
        ApiError(StatusCode::BAD_REQUEST, msg.into())
    }
    pub fn unauthorized() -> Self {
        ApiError(StatusCode::UNAUTHORIZED, "invalid or missing token".into())
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        ApiError(StatusCode::FORBIDDEN, msg.into())
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        ApiError(StatusCode::NOT_FOUND, msg.into())
    }
    pub fn internal(e: impl std::fmt::Display) -> Self {
        tracing::error!(error = %e, "internal error");
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        ApiError::internal(e)
    }
}
impl From<sync_server::StoreError> for ApiError {
    fn from(e: sync_server::StoreError) -> Self {
        ApiError::internal(e)
    }
}
impl From<sync_server::EngineError> for ApiError {
    fn from(e: sync_server::EngineError) -> Self {
        match e {
            sync_server::EngineError::BadRequest(m) => ApiError::bad(m),
            sync_server::EngineError::Denied(d) => ApiError::forbidden(d.to_string()),
            e => ApiError::internal(e),
        }
    }
}
impl From<CallError> for ApiError {
    fn from(e: CallError) -> Self {
        let status = match &e {
            CallError::Retry(_) => StatusCode::SERVICE_UNAVAILABLE,
            CallError::Missing(_) => StatusCode::NOT_FOUND,
            CallError::Forbidden(_) => StatusCode::FORBIDDEN,
            CallError::Conflict(_) => StatusCode::CONFLICT,
        };
        ApiError(status, e.to_string())
    }
}
impl From<SaveError> for ApiError {
    fn from(e: SaveError) -> Self {
        match e {
            SaveError::Invalid(why) => ApiError::bad(why),
            SaveError::Database(e) => ApiError::from(e),
        }
    }
}

/// A refusal in plain text: what a delivery is answered before it has proved who sent it.
pub fn plain_refusal(status: StatusCode, why: &str) -> Response {
    (status, why.to_string()).into_response()
}
pub type ApiResult<T> = Result<T, ApiError>;

#[cfg(test)]
mod tests {
    use super::*;

    /// The phone apps erase what they kept on exactly this answer and on no other 401.
    #[test]
    fn a_dead_session_is_refused_in_the_words_the_phones_know() {
        let refused = ApiError::unauthorized();
        assert_eq!(refused.0, StatusCode::UNAUTHORIZED);
        assert_eq!(refused.1, "invalid or missing token");
    }

    async fn read(r: Response) -> (StatusCode, String) {
        let status = r.status();
        let body = axum::body::to_bytes(r.into_body(), 1024).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn an_error_is_json_and_a_delivery_refusal_is_plain_text() {
        let json = ApiError::bad("no such thing").into_response();
        assert_eq!(
            read(json).await,
            (
                StatusCode::BAD_REQUEST,
                r#"{"error":"no such thing"}"#.into()
            )
        );
        let plain = plain_refusal(StatusCode::UNAUTHORIZED, "not signed");
        assert_eq!(
            read(plain).await,
            (StatusCode::UNAUTHORIZED, "not signed".into())
        );
    }

    #[test]
    fn a_refused_call_keeps_its_status() {
        let cases = [
            (
                CallError::Retry("a".into()),
                StatusCode::SERVICE_UNAVAILABLE,
            ),
            (CallError::Missing("a"), StatusCode::NOT_FOUND),
            (CallError::Forbidden("a".into()), StatusCode::FORBIDDEN),
            (CallError::Conflict("a".into()), StatusCode::CONFLICT),
        ];
        for (error, status) in cases {
            assert_eq!(ApiError::from(error).0, status);
        }
        let invalid = ApiError::from(SaveError::Invalid("bad limit".into()));
        assert_eq!(
            (invalid.0, invalid.1.as_str()),
            (StatusCode::BAD_REQUEST, "bad limit")
        );
    }
}
