use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{
        header::{self, CONTENT_TYPE},
        HeaderMap, HeaderValue, StatusCode,
    },
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    digest::Digest,
    errors::{Error, Result},
    services::manifest_service::ManifestService,
};

const DOCKER_CONTENT_DIGEST: &str = "Docker-Content-Digest";

pub async fn upload_manifest(
    State(service): State<Arc<ManifestService>>,
    Path((name, reference)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse> {
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .ok_or(Error::InvalidManifest)?
        .to_string();

    let digest = Digest::of_bytes(&body);
    let raw: serde_json::Value = serde_json::from_slice(&body)?;
    service
        .create_manifest(&name, &reference, &content_type, digest.as_str(), raw)
        .await?;

    let location = format!("/v2/{}/manifests/{}", name, digest);

    let mut headers = HeaderMap::new();
    headers.insert(header::LOCATION, HeaderValue::from_str(&location)?);
    headers.insert(
        DOCKER_CONTENT_DIGEST,
        HeaderValue::from_str(digest.as_str())?,
    );

    Ok((StatusCode::CREATED, headers))
}

pub async fn get_manifest(
    State(service): State<Arc<ManifestService>>,
    Path((name, reference)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    let manifest = service.get_manifest(&name, &reference).await?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&manifest.media_type)?,
    );
    headers.insert(
        DOCKER_CONTENT_DIGEST,
        HeaderValue::from_str(&manifest.digest)?,
    );

    Ok((StatusCode::OK, headers, Json(manifest.raw)))
}

pub async fn delete_manifest(
    State(service): State<Arc<ManifestService>>,
    Path((name, reference)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    let _manifest = service.delete_manifest(&name, &reference).await?;
    Ok(StatusCode::ACCEPTED)
}

pub async fn list_tags(
    State(service): State<Arc<ManifestService>>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse> {
    let tags = service.get_tags(&name).await?;
    let tag_names: Vec<String> = tags.into_iter().map(|t| t.name).collect();
    Ok(Json(json!({
        "name": name,
        "tags": tag_names,
    })))
}

#[derive(Debug, Deserialize)]
pub struct CatalogQuery {
    n: Option<i64>,
    last: Option<String>,
}

pub async fn get_repositories(
    State(service): State<Arc<ManifestService>>,
    Query(params): Query<CatalogQuery>,
) -> Result<impl IntoResponse> {
    let n = params.n.unwrap_or(100).clamp(1, 1000);
    let last = params.last.as_deref();

    let repositories = service.get_repositories(last, n).await?;

    let mut response = (
        StatusCode::OK,
        Json(json!({
            "repositories": repositories,
        })),
    )
        .into_response();

    if repositories.len() as i64 == n {
        if let Some(last_repo) = repositories.last() {
            let next_link = format!("</v2/_catalog?n={}&last={}>; rel=\"next\"", n, last_repo);
            response
                .headers_mut()
                .insert(header::LINK, next_link.parse().unwrap());
        }
    }

    Ok(response)
}

pub async fn get_manifest_summary(
    State(service): State<Arc<ManifestService>>,
    Path((name, reference)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    let summary = service.get_image_summary(&name, &reference).await?;

    Ok((StatusCode::OK, Json(summary)))
}
