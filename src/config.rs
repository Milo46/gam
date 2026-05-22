use std::{env, path::PathBuf};

pub struct Config {
    pub port: i32,
    pub storage_path: PathBuf,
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
        })
    }
}
