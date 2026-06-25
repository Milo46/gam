use std::sync::Arc;

use sqlx::PgPool;
use tower::{make::Shared, util::MapRequestLayer, Layer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::{
    api::server::AppState,
    auth::AuthConfig,
    config::Config,
    errors::Result,
    services::{blob_service::BlobService, manifest_service::ManifestService},
    storage::{
        fs_blob_storage::FsBlobStorage, manifest_repository::PgManifestRepository,
        session_repository::PgSessionRepository, tag_repository::PgTagRepository,
    },
};

pub mod api;
pub mod auth;
pub mod config;
pub mod digest;
pub mod errors;
pub mod models;
pub mod services;
pub mod storage;

fn init_tracing() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer().json())
        .init();
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    dotenvy::dotenv().ok();
    let config = Config::from_env().expect("Failed to load config");

    let pool = PgPool::connect(&config.database_url)
        .await
        .expect("Failed to connect to the database");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run migrations on the database");

    let blob_service = {
        let blob_storage = Arc::new(FsBlobStorage::new(config.storage_path).await?);
        let session_repository = Arc::new(PgSessionRepository::new(pool.clone()));
        Arc::new(BlobService::new(blob_storage, session_repository))
    };

    let manifest_service = {
        let manifest_repository = Arc::new(PgManifestRepository::new(pool.clone()));
        let tag_repository = Arc::new(PgTagRepository::new(pool.clone()));
        Arc::new(ManifestService::new(manifest_repository, tag_repository))
    };

    let auth_config = AuthConfig {
        password_hash: config.password_hash,
    };

    let app = api::server::router(AppState::new(
        blob_service,
        manifest_service,
        auth_config,
        pool,
    ));
    let app = MapRequestLayer::new(crate::api::middleware::normalize_registry_request).layer(app);
    let app = Shared::new(app);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", config.port))
        .await
        .expect(&format!(
            "Failed to create the server on the 127.0.0.1:{}",
            config.port
        ));

    println!("Listening on 0.0.0.0:{}", config.port);

    axum::serve(listener, app)
        .await
        .expect("Failed to serve the application");

    Ok(())
}
