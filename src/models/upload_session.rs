use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct UploadSession {
    pub uuid: Uuid,
    pub repository: String,
    pub offset_bytes: i64,
}
