use api_types::Health;
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/healthz", get(healthz))
}

async fn healthz(State(state): State<AppState>) -> (axum::http::StatusCode, Json<Health>) {
    let database = sqlx::query("SELECT 1").execute(&state.db).await.is_ok();
    let ffmpeg = nada_media::tools_available(&state.config.ffmpeg, &state.config.ffprobe).await;
    let ok = database && (ffmpeg || !state.config.worker_enabled);
    let status = if ok { axum::http::StatusCode::OK } else { axum::http::StatusCode::SERVICE_UNAVAILABLE };
    (status, Json(Health { ok, database, ffmpeg, version: env!("CARGO_PKG_VERSION").into() }))
}
