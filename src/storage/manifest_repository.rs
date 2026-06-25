use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{prelude::FromRow, PgPool};

use crate::{
    errors::{Error, Result},
    models::manifest::{Manifest, ManifestBlob},
};

#[derive(Debug, Clone, FromRow)]
struct ManifestRow {
    id: i64,
    repository: String,
    manifest_digest: String,
    media_type: String,
    schema_version: i32,
    config_digest: String,
    config_size: i64,
    created_at: DateTime<Utc>,
    total_size: Option<i64>,
    raw_manifest: serde_json::Value,
}

#[derive(Debug, Clone, FromRow)]
struct ManifestBlobRow {
    manifest_id: i64,
    ord: i32,
    blob_digest: String,
    blob_size: i64,
    media_type: String,
}

impl From<(ManifestRow, Vec<ManifestBlobRow>)> for Manifest {
    fn from((row, blobs): (ManifestRow, Vec<ManifestBlobRow>)) -> Self {
        Manifest {
            repository: row.repository,
            digest: row.manifest_digest,
            media_type: row.media_type,
            schema_version: row.schema_version,
            config_digest: row.config_digest,
            config_size: row.config_size,
            created_at: row.created_at,
            raw: row.raw_manifest,
            blobs: blobs.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<ManifestBlobRow> for ManifestBlob {
    fn from(b: ManifestBlobRow) -> Self {
        ManifestBlob {
            digest: b.blob_digest,
            size: b.blob_size,
            media_type: b.media_type,
        }
    }
}

#[async_trait]
pub trait ManifestRepository: Send + Sync {
    async fn get(&self, name: &str, digest: &str) -> Result<Manifest>;
    async fn put(&self, name: &str, manifest: &Manifest) -> Result<String>;
    async fn delete(&self, repository: &str, digest: &str) -> Result<Manifest>;
    async fn exists(&self, repository: &str, digest: &str) -> Result<bool>;
    async fn list_repositories(&self, last: Option<&str>, n: i64) -> Result<Vec<String>>;
}

pub struct PgManifestRepository {
    pool: PgPool,
}

impl PgManifestRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ManifestRepository for PgManifestRepository {
    async fn get(&self, name: &str, digest: &str) -> Result<Manifest> {
        let row = sqlx::query_as::<_, ManifestRow>(
            r#"
            SELECT * FROM manifests
            WHERE repository = $1
                AND manifest_digest = $2
            "#,
        )
        .bind(name)
        .bind(digest)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(Error::ManifestNotFound {
            repository: name.to_string(),
            digest: digest.to_string(),
        })?;

        let blobs = sqlx::query_as::<_, ManifestBlobRow>(
            "SELECT * FROM manifest_blobs WHERE manifest_id = $1 ORDER BY ord",
        )
        .bind(row.id)
        .fetch_all(&self.pool)
        .await?;

        Ok((row, blobs).into())
    }

    async fn put(&self, name: &str, manifest: &Manifest) -> Result<String> {
        let mut tx = self.pool.begin().await?;

        let row = sqlx::query_as::<_, ManifestRow>(
            r#"
            INSERT INTO manifests (repository, manifest_digest, media_type, schema_version, config_digest, config_size, raw_manifest)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (manifest_digest) DO UPDATE
                SET media_type = EXCLUDED.media_type,
                    raw_manifest = EXCLUDED.raw_manifest
            RETURNING *
            "#,
        )
        .bind(name)
        .bind(&manifest.digest)
        .bind(&manifest.media_type)
        .bind(manifest.schema_version)
        .bind(&manifest.config_digest)
        .bind(manifest.config_size)
        .bind(&manifest.raw)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM manifest_blobs WHERE manifest_id = $1")
            .bind(row.id)
            .execute(&mut *tx)
            .await?;

        for (ord, blob) in manifest.blobs.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO manifest_blobs (manifest_id, ord, blob_digest, blob_size, media_type)
                VALUES ($1, $2, $3, $4, $5)
                "#,
            )
            .bind(row.id)
            .bind(ord as i32)
            .bind(&blob.digest)
            .bind(blob.size)
            .bind(&blob.media_type)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        Ok(row.manifest_digest)
    }

    async fn delete(&self, repository: &str, digest: &str) -> Result<Manifest> {
        let mut tx = self.pool.begin().await?;

        // Lock the manifest row to prevent concurrent tag inserts that would
        // otherwise race with our deletion and cause FK constraint failures.
        let manifest_id: i64 = sqlx::query_scalar(
            "SELECT id FROM manifests WHERE repository = $1 AND manifest_digest = $2 FOR UPDATE",
        )
        .bind(repository)
        .bind(digest)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::ManifestNotFound {
            repository: repository.to_string(),
            digest: digest.to_string(),
        })?;

        let blobs = sqlx::query_as::<_, ManifestBlobRow>(
            "SELECT * FROM manifest_blobs WHERE manifest_id = $1 ORDER BY ord",
        )
        .bind(manifest_id)
        .fetch_all(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM tags WHERE repository = $1 AND manifest_digest = $2")
            .bind(repository)
            .bind(digest)
            .execute(&mut *tx)
            .await?;

        let row = sqlx::query_as::<_, ManifestRow>(
            "DELETE FROM manifests WHERE repository = $1 AND manifest_digest = $2 RETURNING *",
        )
        .bind(repository)
        .bind(digest)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::ManifestNotFound {
            repository: repository.to_string(),
            digest: digest.to_string(),
        })?;

        tx.commit().await?;

        Ok((row, blobs).into())
    }

    async fn exists(&self, repository: &str, digest: &str) -> Result<bool> {
        let exists = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM manifests WHERE repository = $1 AND manifest_digest = $2)",
        )
        .bind(repository)
        .bind(digest)
        .fetch_one(&self.pool)
        .await?;

        Ok(exists)
    }

    async fn list_repositories(&self, last: Option<&str>, n: i64) -> Result<Vec<String>> {
        let repos: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT DISTINCT repository FROM manifests
            WHERE ($1::text IS NULL OR repository > $1)
            ORDER BY repository
            LIMIT $2
            "#,
        )
        .bind(last)
        .bind(n)
        .fetch_all(&self.pool)
        .await?;

        Ok(repos)
    }
}
