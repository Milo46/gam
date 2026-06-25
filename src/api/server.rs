use std::sync::Arc;

use axum::{
    extract::State, http::StatusCode, middleware, response::IntoResponse, routing::get, Json,
    Router,
};
use serde::Serialize;
use sqlx::PgPool;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::{
    api,
    auth::{basic_auth_middleware, AuthConfig},
    services::{blob_service::BlobService, manifest_service::ManifestService},
};

#[derive(Clone)]
pub struct AppState {
    pub blob_service: Arc<BlobService>,
    pub manifest_service: Arc<ManifestService>,
    pub auth_config: AuthConfig,
    db_pool: PgPool,
}

impl AppState {
    pub fn new(
        blob_service: Arc<BlobService>,
        manifest_service: Arc<ManifestService>,
        auth_config: AuthConfig,
        db_pool: PgPool,
    ) -> Self {
        AppState {
            blob_service,
            manifest_service,
            auth_config,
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
    let db_pool = app_state.db_pool.clone();
    let auth_config = app_state.auth_config.clone();

    let docker_helpers = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .with_state(db_pool);

    let protected_routes = Router::new()
        .nest("/v2/", api::v2::router(app_state))
        .layer(middleware::from_fn_with_state(
            auth_config,
            basic_auth_middleware,
        ));

    Router::new()
        .merge(docker_helpers)
        .merge(protected_routes)
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
}
