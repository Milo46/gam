use crate::digest::Digest;
use async_trait::async_trait;
use axum::body::Bytes;
use futures_util::stream::BoxStream;
use tokio::io::AsyncRead;
use uuid::Uuid;

use crate::errors::Result;

pub struct BlobDownload {
    pub reader: Box<dyn AsyncRead + Send + Unpin>,
    pub size: Option<u64>,
}

#[async_trait]
pub trait BlobStorage: Send + Sync {
    async fn create_upload(&self, uuid: Uuid) -> Result<()>;
    /// Appends the stream to the upload file chunk by chunk and returns the new total size.
    async fn append_stream(
        &self,
        uuid: Uuid,
        stream: BoxStream<'static, std::io::Result<Bytes>>,
    ) -> Result<i64>;
    async fn finalize_upload(&self, uuid: Uuid, digest: &Digest) -> Result<Digest>;
    async fn delete_upload(&self, uuid: Uuid) -> Result<()>;
    async fn blob_exists(&self, digest: &Digest) -> Result<bool>;
    async fn blob_size(&self, digest: &Digest) -> Result<u64>;
    async fn open_blob(&self, digest: &Digest) -> Result<BlobDownload>;
    async fn delete_blob(&self, digest: &Digest) -> Result<()>;
}
