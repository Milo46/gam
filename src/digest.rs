use core::fmt;

use crate::errors::Error;
use serde::{Deserialize, Deserializer};
use sha2::{Digest as _, Sha256};

const PREFIX: &str = "sha256:";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Digest(String);

impl Digest {
    pub fn parse(s: &str) -> Result<Self, Error> {
        let hex = s
            .strip_prefix(PREFIX)
            .ok_or_else(|| Error::InvalidDigest(s.to_owned()))?;

        let valid = hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !valid {
            return Err(Error::InvalidDigest(s.to_owned()));
        }
        Ok(Self(s.to_owned()))
    }

    pub fn of_bytes(data: &[u8]) -> Self {
        Self(format!("{PREFIX}{}", hex::encode(Sha256::digest(data))))
    }

    pub fn from_hasher(hasher: Sha256) -> Self {
        Self(format!("{PREFIX}{}", hex::encode(hasher.finalize())))
    }

    pub fn hex(&self) -> &str {
        &self.0[PREFIX.len()..]
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Digest {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Digest::parse(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_digest() {
        let d = format!("sha256:{}", "a".repeat(64));
        assert!(Digest::parse(&d).is_ok());
    }

    #[test]
    fn rejects_traversal_and_junk() {
        for bad in [
            "sha256:../../etc/passwd",
            "sha256:../../../data/blobs",
            "sha256:",
            &format!("sha256:{}", "A".repeat(64)), // uppercase
            &format!("sha256:{}", "a".repeat(63)),
            &format!("sha512:{}", "a".repeat(64)),
            "/etc/passwd",
        ] {
            assert!(Digest::parse(bad).is_err(), "accepted {bad}");
        }
    }
}
