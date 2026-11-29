use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);

impl ApiError {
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
pub type ApiResult<T> = Result<T, ApiError>;
