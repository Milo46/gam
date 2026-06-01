use uuid::Uuid;

pub struct UploadSession {
    pub uuid: Uuid,
    pub repository: String,
    pub offset_bytes: i64,
}
