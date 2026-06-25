use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use base64::{engine::general_purpose, Engine as _};

#[derive(Clone)]
pub struct AuthConfig {
    pub password_hash: String,
}

pub async fn basic_auth_middleware(
    State(config): State<AuthConfig>,
    request: Request,
    next: Next,
) -> Response {
    let authorized = {
        let maybe_pass = request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .and_then(|h| extract_password(h));

        if let Some(pass) = maybe_pass {
            let hash = config.password_hash.clone();
            tokio::task::spawn_blocking(move || bcrypt::verify(&pass, &hash).unwrap_or(false))
                .await
                .unwrap_or(false)
        } else {
            false
        }
    };

    if authorized {
        next.run(request).await
    } else {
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
