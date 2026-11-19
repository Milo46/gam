use std::{env, path::PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("environment variable {0} must be set")]
    Missing(&'static str),

    #[error("environment variable {name} has invalid value {value:?}")]
    Invalid { name: &'static str, value: String },
}

pub struct Config {
    pub port: i32,
    pub storage_path: PathBuf,
    pub database_url: String,
    pub password_hash: String,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let port = match env::var("PORT") {
            Ok(value) => value.parse().map_err(|_| ConfigError::Invalid {
                name: "PORT",
                value,
            })?,
            Err(_) => 5000,
        };

        Ok(Config {
            storage_path: PathBuf::from(
                env::var("STORAGE_PATH").unwrap_or_else(|_| "/data".to_string()),
            ),
            port,
            database_url: required("DATABASE_URL")?,
            password_hash: required("SECRET_AUTH_PASSWORD_HASH")?,
        })
    }
}

fn required(name: &'static str) -> Result<String, ConfigError> {
    env::var(name).map_err(|_| ConfigError::Missing(name))
}
