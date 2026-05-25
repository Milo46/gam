use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{errors::Result, storage::blob_repository::BlobRepository};

#[derive(Debug, Deserialize)]
pub struct CompleteUploadParams {
    pub digest: String,
}

pub async fn start_upload(
    State(repo): State<Arc<dyn BlobRepository>>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse> {
    let session = repo.create_session(&name).await?;
    let location = format!("/v2/{}/blobs/uploads/{}", name, session.uuid);

    let mut headers = HeaderMap::new();
    headers.insert("Location", HeaderValue::from_str(&location)?);
    headers.insert("Range", HeaderValue::from_static("0-0"));
    headers.insert(
        "Docker-Upload-UUID",
        HeaderValue::from_str(&session.uuid.to_string())?,
    );

    Ok((StatusCode::ACCEPTED, headers))
}

pub async fn patch_upload(
    State(repo): State<Arc<dyn BlobRepository>>,
    Path((name, uuid)): Path<(String, Uuid)>,
    body: Bytes,
) -> Result<impl IntoResponse> {
    let _session = repo.get_session(uuid, &name).await?;

    let new_offset = repo.append_chunk(uuid, body).await?;
    let range = format!("0-{}", new_offset - 1);

    let mut headers = HeaderMap::new();
    headers.insert("Range", HeaderValue::from_str(&range)?);
    headers.insert(
        "Docker-Upload-UUID",
        HeaderValue::from_str(&uuid.to_string())?,
    );

    Ok((StatusCode::ACCEPTED, headers))
}

pub async fn complete_upload(
    State(repo): State<Arc<dyn BlobRepository>>,
    Path((name, uuid)): Path<(String, Uuid)>,
    Query(params): Query<CompleteUploadParams>,
    body: Bytes,
) -> Result<impl IntoResponse> {
    let _session = repo.get_session(uuid, &name).await?;

    if !body.is_empty() {
        repo.append_chunk(uuid, body).await?;
    }

    let digest = repo.complete_upload(uuid, &params.digest).await?;
    let location = format!("/v2/{}/blobs/{}", name, digest);

    let mut headers = HeaderMap::new();
    headers.insert("Location", HeaderValue::from_str(&location)?);
    headers.insert("Docker-Content-Digest", HeaderValue::from_str(&digest)?);

    Ok((StatusCode::CREATED, headers))
}

pub async fn check_blob(
    State(repo): State<Arc<dyn BlobRepository>>,
    Path((name, digest)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    let blob_size = repo.get_blob_size(&digest).await?;

    let mut headers = HeaderMap::new();
    headers.insert("Docker-Content-Digest", HeaderValue::from_str(&digest)?);
    headers.insert("Content-Length", HeaderValue::from(blob_size));

    Ok((StatusCode::OK, headers))
}
