//! Queue and player state synced across devices (Rilis 2).

use std::collections::HashSet;

use api_types::{PlayerStateDto, PlayerStateResponse};
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use nada_core::player as rules;
use nada_db::player as repo;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/me/queue", get(get_queue).put(put_queue))
}

/// The stored queue minus tracks that were deleted or made private since, with every
/// remaining track resolved so the client renders the queue without extra calls.
async fn load(state: &AppState, user: &AuthUser) -> ApiResult<Json<PlayerStateResponse>> {
    let Some(stored) = repo::get(&state.db, user.id).await? else {
        return Ok(Json(PlayerStateResponse { state: None, tracks: Vec::new() }));
    };
    let ids: Vec<Uuid> = stored.queue.iter().map(|e| e.track_id.0).collect::<HashSet<_>>().into_iter().collect();
    let rows = repo::viewable_tracks(&state.db, user.id, &ids).await?;
    let viewable: HashSet<Uuid> = rows.iter().map(|r| r.id).collect();
    let (queue, idx) = rules::prune_queue(stored.queue, stored.idx, |e| viewable.contains(&e.track_id.0));
    let mut tracks = Vec::with_capacity(rows.len());
    let mut seen = HashSet::new();
    for entry in &queue {
        if seen.insert(entry.track_id.0)
            && let Some(row) = rows.iter().find(|r| r.id == entry.track_id.0)
        {
            tracks.push(row.to_summary(state.urls()));
        }
    }
    Ok(Json(PlayerStateResponse { state: Some(PlayerStateDto { queue, idx, ..stored }), tracks }))
}

async fn get_queue(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<PlayerStateResponse>> {
    load(&state, &user).await
}

/// Answers with the state now stored: the caller's own, or the newer state that beat a write
/// based on an outdated `updated_at`, so the losing device resyncs from the response.
async fn put_queue(State(state): State<AppState>, user: AuthUser, Json(input): Json<PlayerStateDto>) -> ApiResult<Json<PlayerStateResponse>> {
    rules::check_state(&input)?;
    repo::put(&state.db, user.id, &input).await?;
    load(&state, &user).await
}
