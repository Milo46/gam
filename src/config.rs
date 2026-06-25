use std::{env, path::PathBuf};

pub struct Config {
    pub port: i32,
    pub storage_path: PathBuf,
    pub database_url: String,
    pub password_hash: String,
}

impl Config {
    pub fn from_env() -> Result<Self, env::VarError> {
        Ok(Config {
            storage_path: PathBuf::from(
                env::var("STORAGE_PATH").unwrap_or_else(|_| "/data".to_string()),
            ),
            port: env::var("PORT")
                .unwrap_or_else(|_| "5000".to_string())
                .parse()
                .expect("PORT must be a number"),
            database_url: env::var("DATABASE_URL")
                .expect("DATABASE_URL must be specified by an environment variable"),
            password_hash: env::var("SECRET_AUTH_PASSWORD_HASH")
                .expect("SECRET_AUTH_PASSWORD_HASH not set"),
        })
    }
}
