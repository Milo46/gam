use std::sync::Arc;

use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
};
use serde::Deserialize;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::{errors::Result, services::blob_service::BlobService};

const DOCKER_CONTENT_DIGEST: &str = "Docker-Content-Digest";
const DOCKER_UPLOAD_UUID: &str = "Docker-Upload-UUID";

#[derive(Debug, Deserialize)]
pub struct CompleteUploadParams {
    pub digest: String,
}

pub async fn start_upload(
    State(repo): State<Arc<BlobService>>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse> {
    let session = repo.create_session(&name).await?;
    let location = format!("/v2/{}/blobs/uploads/{}", name, session.uuid);

    let mut headers = HeaderMap::new();
    headers.insert(header::LOCATION, HeaderValue::from_str(&location)?);
    headers.insert(header::RANGE, HeaderValue::from_static("0-0"));
    headers.insert(
        DOCKER_UPLOAD_UUID,
        HeaderValue::from_str(session.uuid.to_string().as_str())?,
    );

    Ok((StatusCode::ACCEPTED, headers))
}

pub async fn patch_upload(
    State(repo): State<Arc<BlobService>>,
    Path((name, uuid)): Path<(String, Uuid)>,
    body: Bytes,
) -> Result<impl IntoResponse> {
    let session = repo.get_session(uuid, &name).await?;

    let new_offset = if body.is_empty() {
        session.offset_bytes
    } else {
        repo.append_chunk(uuid, body).await?
    };

    let range = format!("0-{}", new_offset.saturating_sub(1));

    let mut headers = HeaderMap::new();
    headers.insert(header::RANGE, HeaderValue::from_str(&range)?);
    headers.insert(
        DOCKER_UPLOAD_UUID,
        HeaderValue::from_str(&uuid.to_string())?,
    );

    Ok((StatusCode::ACCEPTED, headers))
}

pub async fn complete_upload(
    State(repo): State<Arc<BlobService>>,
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
    headers.insert(header::LOCATION, HeaderValue::from_str(&location)?);
    headers.insert(DOCKER_CONTENT_DIGEST, HeaderValue::from_str(&digest)?);

    Ok((StatusCode::CREATED, headers))
}

pub async fn delete_upload(
    State(repo): State<Arc<BlobService>>,
    Path((name, uuid)): Path<(String, Uuid)>,
) -> Result<impl IntoResponse> {
    repo.get_session(uuid, &name).await?;
    repo.delete_session(uuid).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn check_blob(
    State(repo): State<Arc<BlobService>>,
    Path((_name, digest)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    let blob_size = repo.get_blob_size(&digest).await?;

    let mut headers = HeaderMap::new();
    headers.insert(DOCKER_CONTENT_DIGEST, HeaderValue::from_str(&digest)?);
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(blob_size));

    Ok((StatusCode::OK, headers))
}

pub async fn stream_file(
    State(repo): State<Arc<BlobService>>,
    Path((_name, digest)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    let download = repo.open_blob(&digest).await?;
    let stream = ReaderStream::new(download.reader);
    let body = Body::from_stream(stream);

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(DOCKER_CONTENT_DIGEST, HeaderValue::from_str(&digest)?);
    if let Some(len) = download.size {
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    }

    Ok((StatusCode::OK, headers, body))
}

pub async fn delete_blob(
    State(repo): State<Arc<BlobService>>,
    Path((_name, digest)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    repo.delete_blob(&digest).await?;
    Ok(StatusCode::ACCEPTED)
}
