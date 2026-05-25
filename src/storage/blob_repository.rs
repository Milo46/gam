use async_trait::async_trait;
use axum::body::Bytes;
use tokio::io::AsyncRead;
use uuid::Uuid;

use crate::errors::Result;

#[derive(Clone)]
pub struct UploadSession {
    pub uuid: Uuid,
    pub repository: String,
    pub offset: u64,
}

pub struct BlobDownload {
    pub reader: Box<dyn AsyncRead + Send + Unpin>,
    pub size: Option<u64>,
}

#[async_trait]
pub trait BlobRepository: Send + Sync {
    async fn create_session(&self, repository: &str) -> Result<UploadSession>;
    async fn get_session(&self, uuid: Uuid, repository: &str) -> Result<UploadSession>;
    async fn append_chunk(&self, uuid: Uuid, chunk: Bytes) -> Result<u64>;
    async fn complete_upload(&self, uuid: Uuid, expected_digest: &str) -> Result<String>;
    async fn delete_session(&self, uuid: Uuid) -> Result<()>;

    async fn blob_exists(&self, digest: &str) -> Result<bool>;
    async fn get_blob_size(&self, digest: &str) -> Result<u64>;
    async fn open_blob(&self, digest: &str) -> Result<BlobDownload>;
}
