use std::{process::ExitCode, sync::Arc};

use anyhow::Context;

use gam::{
    api::{self, server::AppState},
    auth::AuthConfig,
    config::Config,
    services::{blob_service::BlobService, manifest_service::ManifestService},
    storage::{
        fs_blob_storage::FsBlobStorage, manifest_repository::PgManifestRepository,
        session_repository::PgSessionRepository, tag_repository::PgTagRepository,
    },
};
use sqlx::PgPool;
use tower::{make::Shared, util::MapRequestLayer, Layer};
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

const DEFAULT_LOG_FILTER: &str = "info";

fn init_tracing() {
    // Problems with the log settings can only be reported once the
    // subscriber exists, so collect them and log them after init.
    let mut warnings = Vec::new();

    let filter = match std::env::var(EnvFilter::DEFAULT_ENV) {
        Ok(directives) => EnvFilter::try_new(&directives).unwrap_or_else(|e| {
            warnings.push(format!(
                "invalid {}={directives:?} ({e}), falling back to {DEFAULT_LOG_FILTER:?}",
                EnvFilter::DEFAULT_ENV
            ));
            EnvFilter::new(DEFAULT_LOG_FILTER)
        }),
        Err(_) => EnvFilter::new(DEFAULT_LOG_FILTER),
    };
    let registry = tracing_subscriber::registry().with(filter);

    let json = || fmt::layer().json().with_span_list(false);

    match std::env::var("LOG_FORMAT").as_deref() {
        Ok("pretty") => registry.with(fmt::layer().pretty()).init(),
        Ok("json") | Err(_) => registry.with(json()).init(),
        Ok(other) => {
            warnings.push(format!(
                "unknown LOG_FORMAT={other:?}, expected \"json\" or \"pretty\"; using json"
            ));
            registry.with(json()).init()
        }
    }

    for warning in warnings {
        tracing::warn!("{warning}");
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %e, "failed to listen for ctrl-c");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(e) => {
                tracing::error!(error = %e, "failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => tracing::info!(signal = "SIGINT", "shutdown signal received, draining connections"),
        () = terminate => tracing::info!(signal = "SIGTERM", "shutdown signal received, draining connections"),
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    dotenvy::dotenv().ok();

    init_tracing();

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!(error = format!("{e:#}"), "fatal error, shutting down");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> anyhow::Result<()> {
    let config = Config::from_env().context("failed to load config")?;

    let pool = PgPool::connect(&config.database_url)
        .await
        .context("failed to connect to the database")?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("failed to run database migrations")?;

    tracing::info!("connected to the database and applied migrations");

    let storage_path = config.storage_path.display().to_string();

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

    let addr = format!("0.0.0.0:{}", config.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .with_context(|| format!("failed to bind {addr}"))?;

    tracing::info!(
        addr,
        storage_path,
        version = env!("CARGO_PKG_VERSION"),
        "server started"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    tracing::info!("server stopped");

    Ok(())
}
