use std::sync::Arc;

use axum::{
    Json, Router,
    routing::{get, post},
};

use blobs::start_upload;

use crate::storage::blob_repository::BlobRepository;

pub mod blobs;
pub mod manifests;
pub mod tags;

pub fn router(blob_repository: Arc<dyn BlobRepository>) -> Router {
    Router::new()
        .route("/", get(health))
        .route("/{name}/blobs/uploads", post(start_upload))
        .with_state(blob_repository)
    // .route("/{name}/blobs/uploads/{uuid}", patch(...).put(...))
}

pub async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({}))
}
