//! `GET /media/{*key}?exp=&sig=`: signed audio and images with HTTP Range. No database access;
//! the signature is the whole permission check, made when the API issued the URL.

use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderValue};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use nada_core::AppError;
use serde::Deserialize;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/media/{*key}", get(serve))
}

#[derive(Deserialize)]
struct SignedQuery {
    exp: Option<String>,
    sig: Option<String>,
}

/// Keys never change content (a replaced file gets a new key), so browsers may keep them.
const IMMUTABLE: HeaderValue = HeaderValue::from_static("private, max-age=31536000, immutable");

async fn serve(State(state): State<AppState>, Path(key): Path<String>, Query(q): Query<SignedQuery>, req: Request) -> ApiResult<Response> {
    let exp = q.exp.as_deref().and_then(|e| e.parse::<i64>().ok()).unwrap_or(0);
    state
        .signer
        .verify(&key, exp, q.sig.as_deref().unwrap_or_default())
        .map_err(|_| AppError::Forbidden("Link media tidak valid atau sudah kedaluwarsa"))?;
    let path = state.store().local_path(&key).map_err(|_| AppError::NotFound("File"))?;
    let mut res = ServeFile::new(path).oneshot(req).await.map_err(AppError::internal)?;
    if res.status().is_success() {
        res.headers_mut().insert(header::CACHE_CONTROL, IMMUTABLE);
    }
    Ok(res.map(Body::new))
}
