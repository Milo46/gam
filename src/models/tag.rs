use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
pub struct Tag {
    pub repository: String,
    pub name: String,
    pub manifest_digest: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
