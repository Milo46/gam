use axum::{Json, Router, routing::get};

pub mod blobs;
pub mod manifests;
pub mod tags;

pub fn router() -> Router {
    Router::new().route("/", get(health))
}

pub async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({}))
}
