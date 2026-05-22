use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
};

use crate::{errors::Result, storage::blob_repository::BlobRepository};

pub async fn start_upload(
    State(repo): State<Arc<dyn BlobRepository>>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse> {
    let session = repo.create_session(&name).await?;
    let location = format!("/v2/{}/blobs/uploads/{}", name, session.uuid);

    let mut headers = HeaderMap::new();
    headers.insert("Location", HeaderValue::from_str(&location)?);
    headers.insert("Range", HeaderValue::from_static("0-0"));

    Ok((StatusCode::ACCEPTED, headers))
}
