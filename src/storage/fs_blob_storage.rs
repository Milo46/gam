use std::{io::ErrorKind, path::PathBuf};

use async_trait::async_trait;
use axum::body::Bytes;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

use crate::{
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

    fn blob_path(&self, digest: &str) -> PathBuf {
        let hash = digest.strip_prefix("sha256:").unwrap_or(digest);
        self.storage_path.join("blobs").join("sha256").join(hash)
    }
}

#[async_trait]
impl BlobStorage for FsBlobStorage {
    async fn create_upload(&self, uuid: Uuid) -> Result<()> {
        tokio::fs::File::create(self.upload_path(uuid)).await?;
        Ok(())
    }

    async fn append_chunk(&self, uuid: Uuid, chunk: Bytes) -> Result<i64> {
        let mut file = tokio::fs::OpenOptions::new()
            .append(true)
            .open(self.upload_path(uuid))
            .await?;
        file.write_all(&chunk).await?;
        let offset = file.metadata().await?.len() as i64;
        Ok(offset)
    }

    async fn finalize_upload(&self, uuid: Uuid, digest: &str) -> Result<String> {
        let upload_path = self.upload_path(uuid);
        let mut file = tokio::fs::File::open(&upload_path).await?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = file.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }

        let actual = format!(
            "sha256:{}",
            hasher
                .finalize()
                .iter()
                .map(|byte| format!("{:02x}", byte))
                .collect::<String>()
        );
        if actual != digest {
            tokio::fs::remove_file(&upload_path).await?;
            return Err(Error::DigestMismatch {
                expected: digest.to_string(),
                actual,
            });
        }

        let final_path = self.blob_path(digest);
        tokio::fs::create_dir_all(final_path.parent().unwrap()).await?;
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

    async fn blob_exists(&self, digest: &str) -> Result<bool> {
        Ok(self.blob_path(digest).exists())
    }

    async fn blob_size(&self, digest: &str) -> Result<u64> {
        match tokio::fs::metadata(self.blob_path(digest)).await {
            Ok(metadata) => Ok(metadata.len()),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                Err(Error::BlobNotFound(digest.to_string()))
            }
            Err(err) => Err(err.into()),
        }
    }

    async fn open_blob(&self, digest: &str) -> Result<BlobDownload> {
        match tokio::fs::File::open(self.blob_path(digest)).await {
            Ok(file) => Ok(BlobDownload {
                size: Some(file.metadata().await?.len()),
                reader: Box::new(file),
            }),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                Err(Error::BlobNotFound(digest.to_string()))
            }
            Err(err) => Err(err.into()),
        }
    }

    async fn delete_blob(&self, digest: &str) -> Result<()> {
        match tokio::fs::remove_file(self.blob_path(digest)).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                Err(Error::BlobNotFound(digest.to_string()))
            }
            Err(err) => Err(err.into()),
        }
    }
}
