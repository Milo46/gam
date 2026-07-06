use axum::{
    extract::DefaultBodyLimit,
    routing::{delete, get, head, patch, post, put},
    Json, Router,
};

use blobs::start_upload;

use crate::api::{
    server::AppState,
    v2::{
        blobs::{
            check_blob, complete_upload, delete_blob, delete_upload, patch_upload, stream_file,
        },
        manifests::{
            delete_manifest, get_manifest, get_manifest_summary, get_repositories, list_tags,
            upload_manifest,
        },
    },
};

pub mod blobs;
pub mod manifests;
pub mod tags;

pub(crate) const V2_PREFIX: &str = "/v2/";
pub(crate) const REPOSITORY_SUFFIXES: &[&str] =
    &["/blobs/uploads/", "/blobs/", "/manifests/", "/tags/list"];

pub fn router(app_state: AppState) -> Router {
    let blobs = Router::new()
        .route("/{name}/blobs/uploads/", post(start_upload))
        .route("/{name}/blobs/uploads/{uuid}", patch(patch_upload))
        .route("/{name}/blobs/uploads/{uuid}", put(complete_upload))
        .route("/{name}/blobs/uploads/{uuid}", delete(delete_upload))
        .route("/{name}/blobs/{*digest}", head(check_blob))
        .route("/{name}/blobs/{*digest}", get(stream_file))
        .route("/{name}/blobs/{*digest}", delete(delete_blob))
        .with_state(app_state.blob_service)
        .layer(DefaultBodyLimit::max(1024 * 1024 * 1024));

    let manifests = Router::new()
        .route("/{name}/manifests/{reference}", put(upload_manifest))
        .route("/{name}/manifests/{reference}", get(get_manifest))
        .route("/{name}/manifests/{reference}", delete(delete_manifest))
        .route(
            "/{name}/manifests/{reference}/summary",
            get(get_manifest_summary),
        )
        .route("/{name}/tags/list", get(list_tags))
        // .route("/{name}/summary", get(get_manifest_summary))
        .route("/_catalog", get(get_repositories))
        .with_state(app_state.manifest_service);

    Router::new()
        .route("/", get(health))
        .merge(blobs)
        .merge(manifests)
}

pub async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({}))
}
