//! The API's error type and the RFC 9457 problem body.
//!
//! Every route answers failures with one small problem document. The detail
//! carries the stage's own message; a store failure and a provider failure are
//! reported as `500` and `502`, so the web UI can tell "our database broke"
//! from "the provider did not answer".

use axum::Json;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

/// One RFC 9457 problem document.
///
/// The `type` is a stable `bakalibrary:problem:<code>` URN, so a client can
/// match it without reading the prose, and `detail` is the handler's message.
/// @openapi
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProblemBody {
    /// The stable problem URN.
    #[serde(rename = "type")]
    pub ty: String,
    /// The status reason phrase.
    pub title: String,
    /// The numeric status.
    pub status: u16,
    /// The handler's message.
    pub detail: String,
    /// The stable code, the URN suffix.
    pub error: String,
}

/// A failed request.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// The named release, event or provider is not there.
    #[error("{0}")]
    NotFound(String),
    /// The request names a value the API cannot use.
    #[error("{0}")]
    BadRequest(String),
    /// A provider request failed, or the provider is not configured.
    #[error("{0}")]
    Upstream(String),
    /// A store read or write failed.
    #[error(transparent)]
    Store(bakalibrary_store::StoreError),
    /// The engine rejected the action.
    #[error(transparent)]
    Engine(bakalibrary_engine::EngineError),
}

impl From<bakalibrary_store::StoreError> for ApiError {
    fn from(error: bakalibrary_store::StoreError) -> Self {
        use bakalibrary_store::StoreError;
        match error {
            StoreError::InvalidOverride { key, reason } => {
                Self::BadRequest(format!("invalid override {key:?}: {reason}"))
            }
            StoreError::MissingRelease { id } => {
                Self::NotFound(format!("release {id} is not in the store"))
            }
            StoreError::MissingTrashItem { id } => {
                Self::NotFound(format!("trash item {id} is not in the store"))
            }
            other => Self::Store(other),
        }
    }
}

impl From<bakalibrary_engine::EngineError> for ApiError {
    fn from(error: bakalibrary_engine::EngineError) -> Self {
        use bakalibrary_engine::EngineError;
        match error {
            EngineError::MissingRelease { id } => {
                Self::NotFound(format!("release {id} is not in the store"))
            }
            EngineError::InvalidAction { reason } => Self::BadRequest(reason),
            EngineError::Store(error) => Self::from(error),
            EngineError::Cleanup(error) => match error {
                bakalibrary_engine::CleanupError::MissingTrash { .. } => {
                    Self::NotFound(error.to_string())
                }
                bakalibrary_engine::CleanupError::Disabled
                | bakalibrary_engine::CleanupError::InvalidPath { .. }
                | bakalibrary_engine::CleanupError::Occupied { .. }
                | bakalibrary_engine::CleanupError::NotTrashed { .. }
                | bakalibrary_engine::CleanupError::MissingRoot { .. } => {
                    Self::BadRequest(error.to_string())
                }
                other => Self::Engine(EngineError::Cleanup(other)),
            },
            other => Self::Engine(other),
        }
    }
}

impl ApiError {
    /// The status this error is served with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self {
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Upstream(_) => StatusCode::BAD_GATEWAY,
            Self::Store(_) | Self::Engine(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The stable code the URN and `error` member carry.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::BadRequest(_) => "invalid_request",
            Self::Upstream(_) => "upstream",
            Self::Store(_) => "store",
            Self::Engine(_) => "engine",
        }
    }

    /// The problem document.
    #[must_use]
    pub fn body(&self) -> ProblemBody {
        let status = self.status();
        ProblemBody {
            ty: format!("bakalibrary:problem:{}", self.code()),
            title: status.canonical_reason().unwrap_or("error").to_owned(),
            status: status.as_u16(),
            detail: self.to_string(),
            error: self.code().to_owned(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        tracing::debug!(status = %self.status(), code = self.code(), detail = %self, "api error");
        let status = self.status();
        let mut response = (status, Json(self.body())).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}

/// The body of an unknown `/api` path.
pub async fn not_found() -> ApiError {
    ApiError::NotFound("no such endpoint".to_owned())
}
