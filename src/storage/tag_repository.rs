use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{prelude::FromRow, PgPool};

use crate::{
    errors::{Error, Result},
    models::tag::Tag,
};

#[derive(Debug, Clone, FromRow)]
struct TagRow {
    id: i64,
    repository: String,
    name: String,
    manifest_digest: String,
    manifest_id: Option<i64>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<TagRow> for Tag {
    fn from(t: TagRow) -> Self {
        Tag {
            repository: t.repository,
            name: t.name,
            manifest_digest: t.manifest_digest,
            created_at: t.created_at,
            updated_at: t.updated_at,
        }
    }
}

#[async_trait]
pub trait TagRepository: Send + Sync {
    async fn get_all(&self, repository: &str) -> Result<Vec<Tag>>;
    async fn upsert(&self, repository: &str, name: &str, manifest_digest: &str) -> Result<Tag>;
    async fn resolve(&self, repository: &str, reference: &str) -> Result<String>;
}

pub struct PgTagRepository {
    pool: PgPool,
}

impl PgTagRepository {
    pub fn new(pool: PgPool) -> Self {
        PgTagRepository { pool }
    }
}

#[async_trait]
impl TagRepository for PgTagRepository {
    async fn get_all(&self, repository: &str) -> Result<Vec<Tag>> {
        let tags = sqlx::query_as::<_, TagRow>("SELECT * FROM tags WHERE repository = $1")
            .bind(repository)
            .fetch_all(&self.pool)
            .await?;

        Ok(tags.into_iter().map(Into::into).collect())
    }

    async fn upsert(&self, repository: &str, name: &str, manifest_digest: &str) -> Result<Tag> {
        let mut tx = self.pool.begin().await?;

        let manifest_id: i64 =
            sqlx::query_scalar("SELECT id FROM manifests WHERE manifest_digest = $1")
                .bind(manifest_digest)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(Error::ManifestNotFound {
                    repository: repository.to_string(),
                    digest: manifest_digest.to_string(),
                })?;

        let row = sqlx::query_as::<_, TagRow>(
            r#"
            INSERT INTO tags (repository, name, manifest_digest, manifest_id)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (repository, name) DO UPDATE
                SET manifest_digest = EXCLUDED.manifest_digest,
                    manifest_id = EXCLUDED.manifest_id,
                    updated_at = now()
            RETURNING *
            "#,
        )
        .bind(repository)
        .bind(name)
        .bind(manifest_digest)
        .bind(manifest_id)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(row.into())
    }

    async fn resolve(&self, repository: &str, reference: &str) -> Result<String> {
        if reference.starts_with("sha256:") {
            return Ok(reference.to_string());
        }

        let digest = sqlx::query_scalar(
            "SELECT manifest_digest FROM tags WHERE repository = $1 AND name = $2",
        )
        .bind(repository)
        .bind(reference)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(Error::TagNotFound {
            repository: repository.to_string(),
            reference: reference.to_string(),
        })?;

        Ok(digest)
    }
}
