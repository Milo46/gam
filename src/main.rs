use std::sync::Arc;

use axum::Router;

use sqlx::PgPool;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::{
    config::Config,
    errors::Result,
    storage::{blob_repository::BlobRepository, fs_blob_repository::FsBlobRepository},
};

pub mod api;
pub mod config;
pub mod errors;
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

    let blob_repository = FsBlobRepository::new(config.storage_path).await?;
    let blob_repository: Arc<dyn BlobRepository> = Arc::new(blob_repository);

    let app = Router::new()
        .nest("/v2/", api::v2::router(blob_repository))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        );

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
