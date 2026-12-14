use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use base64::{engine::general_purpose, Engine as _};
use tokio::sync::RwLock;

struct AuthCacheEntry {
    header_value: String,
    inserted_at: Instant,
}

struct AuthCache {
    entry: Option<AuthCacheEntry>,
    ttl: Duration,
}

impl AuthCache {
    fn new(ttl: Duration) -> Self {
        Self { entry: None, ttl }
    }

    fn get(&self, header_value: &str) -> bool {
        self.entry
            .as_ref()
            .is_some_and(|e| e.header_value == header_value && e.inserted_at.elapsed() < self.ttl)
    }

    fn set(&mut self, header_value: String) {
        self.entry = Some(AuthCacheEntry {
            header_value,
            inserted_at: Instant::now(),
        })
    }
}

#[derive(Clone)]
pub struct AuthConfig {
    pub password_hash: String,
    cache: Arc<RwLock<AuthCache>>,
}

impl AuthConfig {
    pub fn new(password_hash: String) -> Self {
        Self {
            password_hash,
            cache: Arc::new(RwLock::new(AuthCache::new(Duration::from_secs(300)))),
        }
    }
}

pub async fn basic_auth_middleware(
    State(config): State<AuthConfig>,
    request: Request,
    next: Next,
) -> Response {
    let maybe_header = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .map(|s| s.to_string());

    let Some(auth_header) = maybe_header else {
        tracing::debug!("auth: no credentials, sending challenge");
        return unauthorized_response();
    };

    if config.cache.read().await.get(&auth_header) {
        return next.run(request).await;
    }

    let Some(pass) = extract_password(&auth_header) else {
        tracing::warn!("auth: malformed Authorization header");
        return unauthorized_response();
    };

    let hash = config.password_hash.clone();
    let verified = match tokio::task::spawn_blocking(move || bcrypt::verify(&pass, &hash)).await {
        Ok(Ok(verified)) => verified,
        Ok(Err(e)) => {
            // Points at a broken SECRET_AUTH_PASSWORD_HASH, not a bad password.
            tracing::error!(error = %e, "auth: could not verify password against the configured hash");
            false
        }
        Err(e) => {
            tracing::error!(error = %e, "auth: password verification task failed");
            false
        }
    };

    if verified {
        config.cache.write().await.set(auth_header);
        next.run(request).await
    } else {
        tracing::warn!("auth: invalid credentials");
        unauthorized_response()
    }
}

fn extract_password(header_value: &str) -> Option<String> {
    let encoded = header_value.strip_prefix("Basic ")?;
    let decoded = general_purpose::STANDARD.decode(encoded).ok()?;
    let decoded_str = String::from_utf8(decoded).ok()?;
    let (_, pass) = decoded_str.split_once(':')?;
    Some(pass.to_string())
}

fn unauthorized_response() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, r#"Basic realm="registry""#)],
        "Unauthorized",
    )
        .into_response()
}
