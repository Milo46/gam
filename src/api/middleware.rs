use axum::http::{Request, Uri};

use crate::api::v2::{REPOSITORY_SUFFIXES, V2_PREFIX};

#[derive(Clone, Debug)]
pub struct RewrittenFrom(pub String);

pub fn normalize_registry_request<B>(mut req: Request<B>) -> Request<B> {
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(|q| q.to_string());

    if let Some(mut rewritten) = rewrite_path(&path) {
        if let Some(q) = query {
            rewritten.push('?');
            rewritten.push_str(&q);
        }

        if let Ok(new_uri) = Uri::builder().path_and_query(rewritten.as_str()).build() {
            *req.uri_mut() = new_uri;
            req.extensions_mut().insert(RewrittenFrom(path));
        }
    }

    req
}

fn rewrite_path(path: &str) -> Option<String> {
    let rest = path.strip_prefix(V2_PREFIX)?;

    for suffix in REPOSITORY_SUFFIXES {
        if let Some(pos) = rest.find(suffix) {
            let name = &rest[..pos];
            let tail = &rest[pos..];

            if name.is_empty() {
                return None;
            }

            let encoded_name = name.replace('/', "%2F");
            return Some(format!("/v2/{encoded_name}{tail}"));
        }
    }

    None
}
