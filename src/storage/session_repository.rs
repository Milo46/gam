use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{prelude::FromRow, PgPool};
use uuid::Uuid;

use crate::{
    errors::{Error, Result},
    models::upload_session::UploadSession,
};

#[derive(Debug, Clone, FromRow)]
struct UploadSessionRow {
    pk: i64,
    uuid: Uuid,
    repository: String,
    offset_bytes: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

impl From<UploadSessionRow> for UploadSession {
    fn from(row: UploadSessionRow) -> Self {
        UploadSession {
            uuid: row.uuid,
            repository: row.repository,
            offset_bytes: row.offset_bytes,
        }
    }
}

#[async_trait]
pub trait SessionRepository: Send + Sync {
    async fn create_session(&self, repository: &str) -> Result<UploadSession>;
    async fn get_session(&self, uuid: Uuid, repository: &str) -> Result<UploadSession>;
    async fn update_offset(&self, uuid: Uuid, offset: i64) -> Result<()>;
    async fn delete_session(&self, uuid: Uuid) -> Result<UploadSession>;
}

#[derive(Clone)]
pub struct PgSessionRepository {
    pool: PgPool,
}

impl PgSessionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SessionRepository for PgSessionRepository {
    async fn create_session(&self, repository: &str) -> Result<UploadSession> {
        let row = sqlx::query_as::<_, UploadSessionRow>(
            r#"
            INSERT INTO upload_sessions (uuid, repository)
            VALUES ($1, $2)
            RETURNING *
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(repository)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.into())
    }

    async fn get_session(&self, uuid: Uuid, repository: &str) -> Result<UploadSession> {
        let row = sqlx::query_as::<_, UploadSessionRow>(
            r#"
            SELECT * FROM upload_sessions
            WHERE uuid = $1
                AND repository = $2
                AND expires_at > now()
            "#,
        )
        .bind(uuid)
        .bind(repository)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(Error::SessionNotFound(uuid))?;

        Ok(row.into())
    }

    async fn update_offset(&self, uuid: Uuid, offset: i64) -> Result<()> {
        let row = sqlx::query(
            r#"
            UPDATE upload_sessions
            SET offset_bytes = $1,
                updated_at = now()
            WHERE uuid = $2
            "#,
        )
        .bind(offset)
        .bind(uuid)
        .execute(&self.pool)
        .await?;

        if row.rows_affected() == 0 {
            return Err(Error::SessionNotFound(uuid));
        }

        Ok(())
    }

    async fn delete_session(&self, uuid: Uuid) -> Result<UploadSession> {
        let row = sqlx::query_as::<_, UploadSessionRow>(
            r#"
            DELETE FROM upload_sessions
            WHERE uuid = $1
            RETURNING *
            "#,
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(Error::SessionNotFound(uuid))?;

        Ok(row.into())
    }
}
