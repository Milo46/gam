use axum::{
    http::{header::InvalidHeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use uuid::Uuid;

use crate::digest::Digest;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("session not found: {0}")]
    SessionNotFound(Uuid),

    #[error("digest mismatch: expected {expected}, got {actual}")]
    DigestMismatch { expected: Digest, actual: Digest },

    #[error("invalid digest: {0}")]
    InvalidDigest(String),

    #[error("upload not found: {0}")]
    UploadNotFound(Uuid),

    #[error("blob not found: {0}")]
    BlobNotFound(Digest),

    #[error("manifest not found: {repository} {digest}")]
    ManifestNotFound { repository: String, digest: String },

    #[error("invalid manifest")]
    InvalidManifest,

    #[error("tag not found: {repository} {reference}")]
    TagNotFound {
        repository: String,
        reference: String,
    },

    #[error("invalid header value: {0}")]
    InvalidHeader(#[from] InvalidHeaderValue),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl Error {
    pub fn oci_code(&self) -> &'static str {
        match self {
            Error::ManifestNotFound { .. } => "MANIFEST_UNKNOWN",
            Error::BlobNotFound(_) => "BLOB_UNKNOWN",
            Error::DigestMismatch { .. } => "DIGEST_INVALID",
            Error::InvalidDigest(_) => "DIGEST_INVALID",
            Error::InvalidManifest => "MANIFEST_INVALID",
            Error::Json(_) => "MANIFEST_INVALID",
            Error::TagNotFound { .. } => "NAME_UNKNOWN",
            _ => "INTERNAL_ERROR",
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = match &self {
            Error::SessionNotFound(_) => StatusCode::NOT_FOUND,
            Error::UploadNotFound(_) => StatusCode::NOT_FOUND,
            Error::BlobNotFound(_) => StatusCode::NOT_FOUND,
            Error::ManifestNotFound { .. } => StatusCode::NOT_FOUND,
            Error::InvalidManifest => StatusCode::BAD_REQUEST,
            Error::TagNotFound { .. } => StatusCode::NOT_FOUND,
            Error::DigestMismatch { .. } => StatusCode::BAD_REQUEST,
            Error::InvalidDigest(_) => StatusCode::BAD_REQUEST,
            Error::InvalidHeader(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Error::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Error::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Error::Json(_) => StatusCode::BAD_REQUEST,
        };

        let oci_code = &self.oci_code();

        let body_message = match &self {
            Error::Database(e) => {
                tracing::error!(error = %e, "database error");
                "internal server error".to_string()
            }
            Error::Io(e) => {
                tracing::error!(error = %e, "io error");
                "internal server error".to_string()
            }
            _ => self.to_string(),
        };

        let body = Json(json!({
            "errors": [{
                "code": oci_code,
                "message": body_message,
            }]
        }));

        (status, body).into_response()
    }
}

pub type Result<T> = std::result::Result<T, Error>;
