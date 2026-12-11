//! Play events (feed for home, charts, history, recommendations) and listening history.

use api_types::{EventBatch, HistoryEntry, Page, PageQuery, PlaySource};
use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use nada_core::{cursor, events as rules};
use nada_db::events as repo;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/events", post(record)).route("/me/history", get(history))
}

/// Events for tracks the user cannot view are dropped silently: the client cannot fix them,
/// and failing the batch would lose the valid ones. A private session stores nothing.
async fn record(State(state): State<AppState>, user: AuthUser, Json(batch): Json<EventBatch>) -> ApiResult<Json<api_types::Ok>> {
    rules::check_batch(&batch)?;
    if !repo::private_session(&state.db, user.id).await? {
        repo::record(&state.db, user.id, &batch.events).await?;
    }
    Ok(Json(api_types::Ok::YES))
}

async fn history(State(state): State<AppState>, user: AuthUser, Query(q): Query<PageQuery>) -> ApiResult<Json<Page<HistoryEntry>>> {
    let limit = cursor::limit(q.limit);
    let before = q.cursor.as_deref().map(cursor::decode_time).transpose()?;
    let rows = repo::history(&state.db, user.id, before, limit).await?;
    let (rows, next_cursor) = cursor::split_page(rows, limit, |r| cursor::encode_time(r.played_at, r.event_id));
    let items = rows
        .iter()
        .map(|r| HistoryEntry {
            played_at: r.played_at,
            source: PlaySource::parse(&r.source).unwrap_or_default(),
            track: r.track.to_summary(state.urls()),
        })
        .collect();
    Ok(Json(Page { items, next_cursor }))
}
