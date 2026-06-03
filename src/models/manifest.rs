use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
pub struct ManifestBlob {
    pub digest: String,
    pub size: i64,
    pub media_type: String,
}

#[derive(Debug, Clone)]
pub struct Manifest {
    pub repository: String,
    pub digest: String,
    pub media_type: String,
    pub schema_version: i32,
    pub config_digest: String,
    pub config_size: i64,
    pub created_at: DateTime<Utc>,
    pub blobs: Vec<ManifestBlob>,
    pub raw: serde_json::Value,
}
