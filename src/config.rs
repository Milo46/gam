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
            database_url: Self::database_url_from_env(),
            password_hash: env::var("SECRET_AUTH_PASSWORD_HASH")
                .expect("SECRET_AUTH_PASSWORD_HASH not set"),
        })
    }

    fn database_url_from_env() -> String {
        if let Ok(url) = env::var("DATABASE_URL") {
            return url;
        }

        let user = env::var("DATABASE_USER").expect("DATABASE_USER or DATABASE_URL must be set");
        let password =
            env::var("DATABASE_PASSWORD").expect("DATABASE_PASSWORD or DATABASE_URL must be set");
        let host = env::var("DATABASE_HOST").expect("DATABASE_HOST or DATABASE_URL must be set");
        let port = env::var("DATABASE_PORT").expect("DATABASE_PORT or DATABASE_URL must be set");
        let name = env::var("DATABASE_NAME").expect("DATABASE_NAME or DATABASE_URL must be set");

        format!("postgres://{user}:{password}@{host}:{port}/{name}")
    }
}
