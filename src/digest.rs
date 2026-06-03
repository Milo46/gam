use sha2::{Digest, Sha256};

pub fn compute_digest(data: &[u8]) -> String {
    let hash = Sha256::digest(data);
    format!("sha256:{}", hex::encode(hash))
}
