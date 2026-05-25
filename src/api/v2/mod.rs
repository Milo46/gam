use std::sync::Arc;

use axum::{
    Json, Router,
    routing::{get, head, patch, post, put},
};

use blobs::{check_blob, complete_upload, patch_upload, start_upload, stream_file};

use crate::storage::blob_repository::BlobRepository;

pub mod blobs;
pub mod manifests;
pub mod tags;

pub fn router(blob_repository: Arc<dyn BlobRepository>) -> Router {
    Router::new()
        .route("/", get(health))
        .route("/{name}/blobs/uploads", post(start_upload))
        .route("/{name}/blobs/uploads/{uuid}", patch(patch_upload))
        .route("/{name}/blobs/uploads/{uuid}", put(complete_upload))
        .route("/{name}/blobs/{*digest}", head(check_blob))
        .route("/{name}/blobs/{*digest}", get(stream_file))
        .with_state(blob_repository)
}

pub async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({}))
}
