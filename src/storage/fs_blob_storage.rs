use std::{io::ErrorKind, path::PathBuf};

use async_trait::async_trait;
use axum::body::Bytes;
use futures_util::{stream::BoxStream, StreamExt};
use sha2::{Digest as _, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

use crate::{
    digest::Digest,
    errors::{Error, Result},
    storage::blob_storage::{BlobDownload, BlobStorage},
};

pub struct FsBlobStorage {
    storage_path: PathBuf,
}

impl FsBlobStorage {
    pub async fn new(storage_path: PathBuf) -> Result<Self> {
        tokio::fs::create_dir_all(storage_path.join("uploads")).await?;
        tokio::fs::create_dir_all(storage_path.join("blobs").join("sha256")).await?;
        Ok(Self { storage_path })
    }

    fn upload_path(&self, uuid: Uuid) -> PathBuf {
        self.storage_path.join("uploads").join(uuid.to_string())
    }

    fn blob_path(&self, digest: &Digest) -> PathBuf {
        self.storage_path
            .join("blobs")
            .join("sha256")
            .join(digest.hex())
    }
}

#[async_trait]
impl BlobStorage for FsBlobStorage {
    async fn create_upload(&self, uuid: Uuid) -> Result<()> {
        tokio::fs::File::create(self.upload_path(uuid)).await?;
        Ok(())
    }

    async fn append_stream(
        &self,
        uuid: Uuid,
        mut stream: BoxStream<'static, std::io::Result<Bytes>>,
    ) -> Result<i64> {
        let mut file = tokio::fs::OpenOptions::new()
            .append(true)
            .open(self.upload_path(uuid))
            .await?;
        while let Some(chunk) = stream.next().await {
            file.write_all(&chunk?).await?;
        }
        file.flush().await?;
        Ok(file.metadata().await?.len() as i64)
    }

    async fn finalize_upload(&self, uuid: Uuid, expected: &Digest) -> Result<Digest> {
        let upload_path = self.upload_path(uuid);
        let mut file = tokio::fs::File::open(&upload_path).await?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = file.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }

        let actual = Digest::from_hasher(hasher);
        if &actual != expected {
            let _ = tokio::fs::remove_file(&upload_path).await;
            return Err(Error::DigestMismatch {
                expected: expected.clone(),
                actual,
            });
        }

        let final_path = self.blob_path(expected);
        tokio::fs::rename(upload_path, final_path).await?;

        Ok(actual)
    }

    async fn delete_upload(&self, uuid: Uuid) -> Result<()> {
        match tokio::fs::remove_file(self.upload_path(uuid)).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Err(Error::UploadNotFound(uuid)),
            Err(err) => Err(err.into()),
        }
    }

    async fn blob_exists(&self, digest: &Digest) -> Result<bool> {
        Ok(tokio::fs::try_exists(self.blob_path(digest)).await?)
    }

    async fn blob_size(&self, digest: &Digest) -> Result<u64> {
        match tokio::fs::metadata(self.blob_path(digest)).await {
            Ok(metadata) => Ok(metadata.len()),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                Err(Error::BlobNotFound(digest.clone()))
            }
            Err(err) => Err(err.into()),
        }
    }

    async fn open_blob(&self, digest: &Digest) -> Result<BlobDownload> {
        match tokio::fs::File::open(self.blob_path(digest)).await {
            Ok(file) => Ok(BlobDownload {
                size: Some(file.metadata().await?.len()),
                reader: Box::new(file),
            }),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                Err(Error::BlobNotFound(digest.clone()))
            }
            Err(err) => Err(err.into()),
        }
    }

    async fn delete_blob(&self, digest: &Digest) -> Result<()> {
        match tokio::fs::remove_file(self.blob_path(digest)).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                Err(Error::BlobNotFound(digest.clone()))
            }
            Err(err) => Err(err.into()),
        }
    }
}
