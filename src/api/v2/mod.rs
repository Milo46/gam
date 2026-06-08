    use std::sync::Arc;

use axum::{
    extract::DefaultBodyLimit,
    routing::{delete, get, head, patch, post, put},
    Json, Router,
};

use blobs::{check_blob, complete_upload, patch_upload, start_upload, stream_file};

use crate::{
    api::v2::{
        blobs::{delete_blob, delete_upload},
        manifests::{delete_manifest, get_manifest, list_tags, upload_manifest},
    },
    services::{blob_service::BlobService, manifest_service::ManifestService},
};

pub mod blobs;
pub mod manifests;
pub mod tags;

pub fn router(blob_service: Arc<BlobService>, manifest_service: Arc<ManifestService>) -> Router {
    let blobs = Router::new()
        .route("/{name}/blobs/uploads/", post(start_upload))
        .route("/{name}/blobs/uploads/{uuid}", patch(patch_upload))
        .route("/{name}/blobs/uploads/{uuid}", put(complete_upload))
        .route("/{name}/blobs/uploads/{uuid}", delete(delete_upload))
        .route("/{name}/blobs/{*digest}", head(check_blob))
        .route("/{name}/blobs/{*digest}", get(stream_file))
        .route("/{name}/blobs/{*digest}", delete(delete_blob))
        .with_state(blob_service)
        .layer(DefaultBodyLimit::max(1024 * 1024 * 1024));

    let manifests = Router::new()
        .route("/{name}/manifests/{*reference}", put(upload_manifest))
        .route("/{name}/manifests/{*reference}", get(get_manifest))
        .route("/{name}/manifests/{*reference}", delete(delete_manifest))
        .route("/{name}/tags/list", get(list_tags))
        .with_state(manifest_service);

    Router::new()
        .route("/", get(health))
        .merge(blobs)
        .merge(manifests)
}

pub async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({}))
}
