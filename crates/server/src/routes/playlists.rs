//! Playlists: create, read, edit, delete, cover, and adding, removing and reordering tracks.

use std::collections::HashMap;

use api_types::validate as v;
use api_types::*;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::routing::{patch, post, put};
use axum::{Json, Router};
use nada_core::media::{cover_prefix, cover_size_key};
use nada_core::playlists as rules;
use nada_core::policy::{require_owner_or_admin, Actor};
use nada_core::AppError;
use nada_db::playlists::{self as repo, NewPlaylist, PlaylistAccess};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/playlists", post(create))
        .route("/playlists/{id}", axum::routing::get(detail).patch(update).delete(remove))
        .route("/playlists/{id}/cover", put(put_cover).layer(DefaultBodyLimit::max(v::IMAGE_MAX_BYTES as usize)))
        .route("/playlists/{id}/tracks", post(add_tracks).delete(remove_tracks))
        .route("/playlists/{id}/tracks/reorder", patch(reorder))
}

/// A playlist the caller may open. Private playlists of others are 404, so ids do not leak.
async fn viewable(state: &AppState, user: &AuthUser, id: PlaylistId) -> ApiResult<PlaylistAccess> {
    match repo::access(&state.db, id).await? {
        Some(p) if p.can_view(&user.actor()) => Ok(p),
        _ => Err(AppError::NotFound("Playlist").into()),
    }
}

async fn owned(state: &AppState, user: &AuthUser, id: PlaylistId) -> ApiResult<PlaylistAccess> {
    let playlist = viewable(state, user, id).await?;
    require_owner_or_admin(&playlist, &user.actor())?;
    Ok(playlist)
}

/// Fails with 404 unless `owner` may view every track, so a playlist never carries someone
/// else's private track.
async fn require_viewable_tracks(state: &AppState, owner: &Actor, ids: &[TrackId]) -> ApiResult<Vec<Uuid>> {
    let ids: Vec<Uuid> = ids.iter().map(|t| t.0).collect();
    let found = repo::viewable_tracks(&state.db, owner, &ids).await?;
    if ids.iter().any(|id| !found.contains(id)) {
        return Err(AppError::NotFound("Lagu").into());
    }
    Ok(ids)
}

/// Tracks are checked against the owner's view even when an admin edits the playlist.
fn owner_actor(playlist: &PlaylistAccess) -> Actor {
    Actor { id: UserId(playlist.owner_id), role: Role::User }
}

async fn load(state: &AppState, user: &AuthUser, id: PlaylistId) -> ApiResult<Json<Playlist>> {
    let actor = user.actor();
    let row = repo::detail(&state.db, &actor, id).await?.ok_or(AppError::NotFound("Playlist"))?;
    let entries = repo::entries(&state.db, &actor, id).await?;
    let ids: Vec<Uuid> = entries.iter().map(|e| e.track_id).collect();
    let mut tracks: HashMap<Uuid, TrackSummary> = nada_db::tracks::rows_by_ids(&state.db, user.id, &ids)
        .await?
        .iter()
        .map(|r| (r.id, r.to_summary(state.urls())))
        .collect();
    let urls = state.urls();
    let tracks: Vec<PlaylistTrack> = entries
        .iter()
        .filter_map(|e| {
            Some(PlaylistTrack {
                position: e.position,
                added_at: e.added_at,
                added_by: e.added_by().map(|u| u.to_ref(urls)),
                track: tracks.remove(&e.track_id)?,
            })
        })
        .collect();
    Ok(Json(Playlist {
        is_owner: row.summary.owner_id == user.id.0,
        playlist: row.summary.to_summary(urls),
        description: row.description,
        duration_ms: tracks.iter().map(|t| u64::from(t.track.duration_ms)).sum(),
        saved: row.saved,
        category: row.category_slug.zip(row.category_name).map(|(slug, name)| CategoryRef { slug, name }),
        tracks,
    }))
}

async fn create(State(state): State<AppState>, user: AuthUser, Json(req): Json<CreatePlaylistRequest>) -> ApiResult<Json<Playlist>> {
    rules::validate_create(&req)?;
    let (track_ids, _) = rules::dedupe(&req.track_ids, &[]);
    let tracks = require_viewable_tracks(&state, &Actor { id: user.id, role: Role::User }, &track_ids).await?;
    let id = repo::create(
        &state.db,
        &NewPlaylist {
            owner: user.id,
            title: &req.title,
            description: req.description.as_deref(),
            visibility: req.visibility.unwrap_or_default(),
            category: req.category.as_deref(),
            tracks: &tracks,
        },
    )
    .await?;
    load(&state, &user, id).await
}

async fn detail(State(state): State<AppState>, user: AuthUser, Path(id): Path<PlaylistId>) -> ApiResult<Json<Playlist>> {
    viewable(&state, &user, id).await?;
    load(&state, &user, id).await
}

async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<PlaylistId>,
    Json(req): Json<UpdatePlaylistRequest>,
) -> ApiResult<Json<Playlist>> {
    owned(&state, &user, id).await?;
    rules::validate_update(&req)?;
    repo::update(&state.db, id, &req).await?;
    load(&state, &user, id).await
}

async fn remove(State(state): State<AppState>, user: AuthUser, Path(id): Path<PlaylistId>) -> ApiResult<Json<api_types::Ok>> {
    owned(&state, &user, id).await?;
    let cover = repo::delete(&state.db, id).await?;
    remove_prefix(&state, cover).await;
    Ok(Json(api_types::Ok::YES))
}

/// The database already points elsewhere, so a failed delete only leaves orphan files.
async fn remove_prefix(state: &AppState, prefix: Option<String>) {
    if let Some(prefix) = prefix
        && let Err(err) = state.store().delete_prefix(&prefix).await
    {
        tracing::warn!(%prefix, %err, "playlist cover not removed");
    }
}

async fn put_cover(State(state): State<AppState>, user: AuthUser, Path(id): Path<PlaylistId>, body: Bytes) -> ApiResult<Json<Playlist>> {
    owned(&state, &user, id).await?;
    if body.is_empty() {
        return Err(AppError::field("cover", "Pilih gambar dulu").into());
    }
    let processed = tokio::task::spawn_blocking(move || nada_media::cover::process(&body))
        .await
        .map_err(AppError::internal)?
        .map_err(|e| AppError::field("cover", e.to_string()))?;
    let prefix = cover_prefix("playlists", id.0, Uuid::now_v7());
    for (size, bytes) in &processed.sizes {
        state.store().save(&cover_size_key(&prefix, *size), bytes).await.map_err(AppError::internal)?;
    }
    let old = repo::set_cover(&state.db, id, &prefix, &processed.color).await?;
    remove_prefix(&state, old).await;
    load(&state, &user, id).await
}

async fn add_tracks(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<PlaylistId>,
    Json(req): Json<PlaylistTracksRequest>,
) -> ApiResult<Json<AddTracksResponse>> {
    let playlist = owned(&state, &user, id).await?;
    rules::validate_tracks(&req.track_ids, &req.positions)?;
    let (track_ids, positions) = rules::dedupe(&req.track_ids, &req.positions);
    let ids = require_viewable_tracks(&state, &owner_actor(&playlist), &track_ids).await?;
    let added = repo::add_tracks(&state.db, id, user.id, &ids, &positions).await?;
    let (added, skipped): (Vec<TrackId>, Vec<TrackId>) = track_ids.into_iter().partition(|t| added.contains(&t.0));
    Ok(Json(AddTracksResponse { added, skipped }))
}

/// Removing is not reversible here; the client's Undo re-adds the tracks with their old
/// `positions`.
async fn remove_tracks(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<PlaylistId>,
    Json(req): Json<PlaylistTracksRequest>,
) -> ApiResult<Json<Playlist>> {
    owned(&state, &user, id).await?;
    rules::validate_tracks(&req.track_ids, &[])?;
    let ids: Vec<Uuid> = req.track_ids.iter().map(|t| t.0).collect();
    repo::remove_tracks(&state.db, id, &ids).await?;
    load(&state, &user, id).await
}

async fn reorder(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<PlaylistId>,
    Json(req): Json<ReorderRequest>,
) -> ApiResult<Json<Playlist>> {
    owned(&state, &user, id).await?;
    repo::reorder(&state.db, id, req.track_id, req.after).await?;
    load(&state, &user, id).await
}
