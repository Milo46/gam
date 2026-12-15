use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::{
    errors::{Error, Result},
    models::{
        manifest::{Manifest, ManifestBlob},
        tag::Tag,
    },
    storage::{manifest_repository::ManifestRepository, tag_repository::TagRepository},
};

#[derive(Debug, Deserialize)]
struct RawManifestBlob {
    digest: String,
    size: i64,
    #[serde(rename = "mediaType")]
    media_type: String,
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    #[serde(rename = "schemaVersion")]
    schema_version: i32,
    #[serde(rename = "mediaType")]
    media_type: Option<String>,
    config: RawManifestBlob,
    layers: Vec<RawManifestBlob>,
}

#[derive(Debug, Serialize)]
pub struct ImageSummary {
    pub tag: String,
    pub total_size: u64,
    pub layer_count: usize,
}

pub struct ManifestService {
    manifest_repository: Arc<dyn ManifestRepository>,
    tag_repository: Arc<dyn TagRepository>,
}

impl ManifestService {
    pub fn new(
        manifest_repository: Arc<dyn ManifestRepository>,
        tag_repository: Arc<dyn TagRepository>,
    ) -> Self {
        ManifestService {
            manifest_repository,
            tag_repository,
        }
    }

    fn parse_manifest(&self, raw_manifest: serde_json::Value) -> Result<Manifest> {
        let parsed: RawManifest =
            serde_json::from_value(raw_manifest.clone()).map_err(|_| Error::InvalidManifest)?;

        Ok(Manifest {
            repository: String::new(),
            digest: String::new(),
            media_type: parsed.media_type.unwrap_or_default(),
            schema_version: parsed.schema_version,
            config_digest: parsed.config.digest,
            config_size: parsed.config.size,
            created_at: Utc::now(),
            raw: raw_manifest,
            blobs: parsed
                .layers
                .into_iter()
                .map(|l| ManifestBlob {
                    digest: l.digest,
                    size: l.size,
                    media_type: l.media_type,
                })
                .collect(),
        })
    }

    #[instrument(level = "debug", skip_all, fields(%repository, %reference, %digest))]
    pub async fn create_manifest(
        &self,
        repository: &str,
        reference: &str,
        content_type: &str,
        digest: &str,
        raw_manifest: serde_json::Value,
    ) -> Result<Manifest> {
        let mut manifest = self.parse_manifest(raw_manifest)?;
        manifest.repository = repository.to_string();
        manifest.digest = digest.to_string();
        manifest.media_type = content_type.to_string();

        self.manifest_repository.put(repository, &manifest).await?;

        if !reference.starts_with("sha256:") {
            self.tag_repository
                .upsert(repository, reference, digest)
                .await?;
        }

        tracing::info!(
            %repository,
            %reference,
            %digest,
            layers = manifest.blobs.len(),
            "manifest pushed"
        );
        Ok(manifest)
    }

    #[instrument(level = "debug", skip_all, fields(%repository, %reference))]
    pub async fn get_manifest(&self, repository: &str, reference: &str) -> Result<Manifest> {
        let digest = self.tag_repository.resolve(repository, reference).await?;
        tracing::debug!(%digest, "resolved reference");
        let manifest = self.manifest_repository.get(repository, &digest).await?;
        Ok(manifest)
    }

    #[instrument(level = "debug", skip_all, fields(%repository, %reference))]
    pub async fn delete_manifest(&self, repository: &str, reference: &str) -> Result<Manifest> {
        let digest = self.tag_repository.resolve(repository, reference).await?;
        let manifest = self.manifest_repository.delete(repository, &digest).await?;
        tracing::info!(%repository, %reference, %digest, "manifest deleted");
        Ok(manifest)
    }

    #[instrument(level = "debug", skip_all, fields(%repository))]
    pub async fn get_tags(&self, repository: &str) -> Result<Vec<Tag>> {
        self.tag_repository.get_all(repository).await
    }

    #[instrument(level = "debug", skip_all, fields(?last, n))]
    pub async fn get_repositories(&self, last: Option<&str>, n: i64) -> Result<Vec<String>> {
        self.manifest_repository.list_repositories(last, n).await
    }

    #[instrument(level = "debug", skip_all, fields(%repository, %reference))]
    pub async fn get_image_summary(
        &self,
        repository: &str,
        reference: &str,
    ) -> Result<ImageSummary> {
        let digest = self.tag_repository.resolve(repository, reference).await?;
        let manifest = self.manifest_repository.get(repository, &digest).await?;
        let total_size =
            manifest.config_size as u64 + manifest.blobs.iter().map(|l| l.size as u64).sum::<u64>();

        Ok(ImageSummary {
            tag: reference.to_string(),
            total_size,
            layer_count: manifest.blobs.len(),
        })
    }
}
