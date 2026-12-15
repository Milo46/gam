use std::sync::Arc;

use axum::{
    body::Body,
    extract::State,
    http::{Request, Response, StatusCode},
    middleware,
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use serde::Serialize;
use sqlx::PgPool;
use std::time::Duration;
use tower::ServiceBuilder;
use tower_http::{
    classify::ServerErrorsFailureClass, request_id::MakeRequestUuid, trace::TraceLayer,
    ServiceBuilderExt,
};
use tracing::Span;

use crate::{
    api::{
        self,
        middleware::{sanitize_request_id, RewrittenFrom},
    },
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

    // Outermost first: assign the request ID, open the span, echo the ID back.
    let observability = ServiceBuilder::new()
        .map_request(sanitize_request_id)
        .set_x_request_id(MakeRequestUuid)
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(make_request_span)
                .on_response(|res: &Response<Body>, latency: Duration, _span: &Span| {
                    tracing::info!(
                        status = res.status().as_u16(),
                        latency_ms = latency.as_secs_f64() * 1000.0,
                        "finished processing request"
                    );
                })
                .on_failure(
                    |class: ServerErrorsFailureClass, latency: Duration, _span: &Span| {
                        // 5xx statuses are already logged with their cause where the
                        // error is turned into a response; only report failures that
                        // never reach that point, such as a body stream breaking.
                        if let ServerErrorsFailureClass::Error(error) = class {
                            tracing::error!(
                                error,
                                latency_ms = latency.as_secs_f64() * 1000.0,
                                "response failed"
                            );
                        }
                    },
                ),
        )
        .propagate_x_request_id();

    Router::new()
        .merge(protected_routes)
        .layer(observability)
        .merge(docker_helpers)
}

fn make_request_span(req: &Request<Body>) -> Span {
    let request_id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();

    let span = tracing::info_span!(
        "request",
        method = %req.method(),
        uri = %req.uri(),
        request_id,
        original_path = tracing::field::Empty,
    );

    if let Some(RewrittenFrom(path)) = req.extensions().get::<RewrittenFrom>() {
        span.record("original_path", path.as_str());
    }

    span
}
