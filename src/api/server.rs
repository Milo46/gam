use std::sync::Arc;

use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::get, Json, Router};
use serde::Serialize;
use sqlx::PgPool;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::{
    api,
    services::{blob_service::BlobService, manifest_service::ManifestService},
};

#[derive(Clone)]
pub struct AppState {
    blob_service: Arc<BlobService>,
    manifest_service: Arc<ManifestService>,
    db_pool: PgPool,
}

impl AppState {
    pub fn new(
        blob_service: Arc<BlobService>,
        manifest_service: Arc<ManifestService>,
        db_pool: PgPool,
    ) -> Self {
        AppState {
            blob_service,
            manifest_service,
            db_pool,
        }
    }
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    version: &'static str,
}

async fn healthz() -> Json<Health> {
    Json(Health {
        status: "OK",
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[derive(Serialize)]
struct ReadyResponse {
    status: &'static str,
    checks: Checks,
}

#[derive(Serialize)]
struct Checks {
    database: CheckResult,
}

#[derive(Serialize)]
struct CheckResult {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

async fn check_db(pool: &PgPool) -> CheckResult {
    match sqlx::query("SELECT 1").execute(pool).await {
        Ok(_) => CheckResult {
            status: "ok",
            error: None,
        },
        Err(e) => CheckResult {
            status: "fail",
            error: Some(e.to_string()),
        },
    }
}

async fn readyz(State(pool): State<PgPool>) -> impl IntoResponse {
    let db = check_db(&pool).await;
    let healthy = db.status == "ok";

    let code = if healthy {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    (
        code,
        Json(ReadyResponse {
            status: if healthy { "OK" } else { "unavailable" },
            checks: Checks { database: db },
        }),
    )
}

pub fn router(app_state: AppState) -> Router {
    let docker_helpers = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .with_state(app_state.db_pool);

    Router::new()
        .merge(docker_helpers)
        .nest(
            "/v2/",
            api::v2::router(app_state.blob_service, app_state.manifest_service),
        )
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
}
