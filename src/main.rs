use axum::Router;

use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::Config;

pub mod api;
pub mod config;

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
async fn main() {
    init_tracing();

    dotenvy::dotenv().ok();
    let config = Config::from_env().expect("Failed to load config");

    let app = Router::new().nest("/v2", api::v2::router()).layer(
        TraceLayer::new_for_http()
            .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
            .on_response(DefaultOnResponse::new().level(Level::INFO)),
    );

    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{}", config.port))
        .await
        .expect(&format!(
            "Failed to create the server on the 127.0.0.1:{}",
            config.port
        ));

    println!("Listening on 127.0.0.1:{}", config.port);

    axum::serve(listener, app)
        .await
        .expect("Failed to serve the application");
}
