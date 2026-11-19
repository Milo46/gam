use std::sync::Arc;

use gam::{
    api::{self, server::AppState},
    auth::AuthConfig,
    config::Config,
    errors::Result,
    services::{blob_service::BlobService, manifest_service::ManifestService},
    storage::{
        fs_blob_storage::FsBlobStorage, manifest_repository::PgManifestRepository,
        session_repository::PgSessionRepository, tag_repository::PgTagRepository,
    },
};
use sqlx::PgPool;
use tower::{make::Shared, util::MapRequestLayer, Layer};
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let registry = tracing_subscriber::registry().with(filter);

    match std::env::var("LOG_FORMAT").as_deref() {
        Ok("pretty") => registry.with(fmt::layer().pretty()).init(),
        _ => registry.with(fmt::layer().json()).init(),
    }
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

    let auth_config = AuthConfig::new(config.password_hash);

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
        .unwrap_or_else(|e| panic!("Failed to bind 0.0.0.0:{}: {e}", config.port));

    println!("Listening on 0.0.0.0:{}", config.port);

    axum::serve(listener, app)
        .await
        .expect("Failed to serve the application");

    Ok(())
}
