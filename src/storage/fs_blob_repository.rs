use std::{collections::HashMap, io::ErrorKind, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use axum::body::Bytes;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Mutex,
};
use uuid::Uuid;

use crate::{
    errors::{Error, Result},
    storage::blob_repository::{BlobDownload, BlobRepository, UploadSession},
};

pub struct FsBlobRepository {
    storage_path: PathBuf,
    sessions: Arc<Mutex<HashMap<Uuid, UploadSession>>>,
}

impl FsBlobRepository {
    pub async fn new(storage_path: PathBuf) -> Result<Self> {
        tokio::fs::create_dir_all(storage_path.join("uploads")).await?;
        tokio::fs::create_dir_all(storage_path.join("blobs").join("sha256")).await?;

        Ok(Self {
            storage_path,
            sessions: Arc::new(Mutex::new(HashMap::new())),
        })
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
impl BlobRepository for FsBlobRepository {
    async fn create_session(&self, repository: &str) -> Result<UploadSession> {
        let uuid = Uuid::new_v4();
        tokio::fs::create_dir_all(self.storage_path.join("uploads")).await?;
        tokio::fs::File::create(self.upload_path(uuid)).await?;
        let session = UploadSession {
            uuid,
            repository: repository.to_string(),
            offset: 0,
        };
        self.sessions.lock().await.insert(uuid, session.clone());
        Ok(session)
    }

    async fn get_session(&self, uuid: Uuid, repository: &str) -> Result<UploadSession> {
        let session = self
            .sessions
            .lock()
            .await
            .get(&uuid)
            .cloned()
            .ok_or(Error::SessionNotFound(uuid))?;

        if session.repository != repository {
            return Err(Error::SessionNotFound(uuid));
        }

        Ok(session)
    }

    async fn append_chunk(&self, uuid: Uuid, chunk: Bytes) -> Result<u64> {
        let mut file = tokio::fs::OpenOptions::new()
            .append(true)
            .open(self.upload_path(uuid))
            .await?;
        file.write_all(&chunk).await?;
        let offset = file.metadata().await?.len();
        Ok(offset)
    }

    async fn complete_upload(&self, uuid: Uuid, expected_digest: &str) -> Result<String> {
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
        if actual != expected_digest {
            tokio::fs::remove_file(&upload_path).await?;
            return Err(Error::DigestMismatch {
                expected: expected_digest.to_string(),
                actual,
            });
        }

        let final_path = self.blob_path(expected_digest);
        tokio::fs::create_dir_all(final_path.parent().unwrap()).await?;
        tokio::fs::rename(upload_path, final_path).await?;

        Ok(actual)
    }

    async fn blob_exists(&self, digest: &str) -> Result<bool> {
        Ok(self.blob_path(digest).exists())
    }

    async fn delete_session(&self, uuid: Uuid) -> Result<()> {
        self.sessions.lock().await.remove(&uuid);
        tokio::fs::remove_file(self.upload_path(uuid)).await?;
        Ok(())
    }

    async fn get_blob_size(&self, digest: &str) -> Result<u64> {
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
}
