use std::sync::Arc;

use axum::body::Bytes;
use futures_util::stream::BoxStream;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    digest::Digest,
    errors::Result,
    models::upload_session::UploadSession,
    storage::{
        blob_storage::{BlobDownload, BlobStorage},
        session_repository::SessionRepository,
    },
};

pub struct BlobService {
    blob_storage: Arc<dyn BlobStorage>,
    session_repository: Arc<dyn SessionRepository>,
}

impl BlobService {
    pub fn new(
        blob_storage: Arc<dyn BlobStorage>,
        session_repository: Arc<dyn SessionRepository>,
    ) -> Self {
        Self {
            blob_storage,
            session_repository,
        }
    }

    #[instrument(level = "debug", skip_all, fields(%repository, uuid = tracing::field::Empty))]
    pub async fn create_session(&self, repository: &str) -> Result<UploadSession> {
        let session = self.session_repository.create_session(repository).await?;
        self.blob_storage.create_upload(session.uuid).await?;
        tracing::Span::current().record("uuid", tracing::field::display(session.uuid));
        tracing::debug!("upload session created");
        Ok(session)
    }

    #[instrument(level = "debug", skip_all, fields(%uuid, %repository))]
    pub async fn get_session(&self, uuid: Uuid, repository: &str) -> Result<UploadSession> {
        self.session_repository.get_session(uuid, repository).await
    }

    #[instrument(level = "debug", skip_all, fields(%uuid))]
    pub async fn delete_session(&self, uuid: Uuid) -> Result<()> {
        self.blob_storage.delete_upload(uuid).await?;
        self.session_repository.delete_session(uuid).await?;
        tracing::debug!("upload session cancelled");
        Ok(())
    }

    #[instrument(level = "debug", skip_all, fields(%uuid))]
    pub async fn append_stream(
        &self,
        uuid: Uuid,
        stream: BoxStream<'static, std::io::Result<Bytes>>,
    ) -> Result<i64> {
        let offset = self.blob_storage.append_stream(uuid, stream).await?;
        self.session_repository.update_offset(uuid, offset).await?;
        tracing::debug!(offset, "appended chunk to upload");
        Ok(offset)
    }

    #[instrument(level = "debug", skip_all, fields(%uuid, %digest))]
    pub async fn complete_upload(&self, uuid: Uuid, digest: &Digest) -> Result<Digest> {
        let actual_digest = self.blob_storage.finalize_upload(uuid, digest).await?;
        self.session_repository.delete_session(uuid).await?;
        tracing::info!(%uuid, digest = %actual_digest, "blob uploaded");
        Ok(actual_digest)
    }

    #[instrument(level = "debug", skip_all, fields(%digest))]
    pub async fn get_blob_size(&self, digest: &Digest) -> Result<u64> {
        self.blob_storage.blob_size(digest).await
    }

    #[instrument(level = "debug", skip_all, fields(%digest))]
    pub async fn open_blob(&self, digest: &Digest) -> Result<BlobDownload> {
        self.blob_storage.open_blob(digest).await
    }

    #[instrument(level = "debug", skip_all, fields(%digest))]
    pub async fn delete_blob(&self, digest: &Digest) -> Result<()> {
        self.blob_storage.delete_blob(digest).await?;
        tracing::info!(%digest, "blob deleted");
        Ok(())
    }
}
