//! Tracks: list, detail, edit, delete, playback URL, lyrics, waveform, cover.

use api_types::validate as v;
use api_types::{lrc, Lyrics, Page, Playback, TrackDetail, TrackId, TrackListQuery, TrackMetadataInput, TrackStatus, TrackSummary, UserId, Waveform};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use nada_core::media::{cover_prefix, cover_size_key};
use nada_core::policy::require_owner_or_admin;
use nada_core::tracks::{metadata_edit, pick_rendition, TrackSort};
use nada_core::{cursor, AppError};
use nada_db::tracks::{self as repo, ListCursor, TrackAccess};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/tracks", get(list))
        .route("/tracks/{id}", get(detail).patch(update).delete(remove))
        .route("/tracks/{id}/playback", get(playback))
        .route("/tracks/{id}/lyrics", get(lyrics))
        .route("/tracks/{id}/waveform", get(waveform))
        .route("/tracks/{id}/cover", put(put_cover).layer(DefaultBodyLimit::max(v::IMAGE_MAX_BYTES as usize)))
}

/// A track the caller may see. Private tracks of others are 404, so ids do not leak.
async fn viewable(state: &AppState, user: &AuthUser, id: TrackId) -> ApiResult<TrackAccess> {
    match repo::access(&state.db, id).await? {
        Some(t) if t.can_view(&user.actor()) => Ok(t),
        _ => Err(AppError::NotFound("Lagu").into()),
    }
}

async fn owned(state: &AppState, user: &AuthUser, id: TrackId) -> ApiResult<TrackAccess> {
    let track = viewable(state, user, id).await?;
    require_owner_or_admin(&track, &user.actor())?;
    Ok(track)
}

async fn load_detail(state: &AppState, user: &AuthUser, id: TrackId) -> ApiResult<Json<TrackDetail>> {
    let access = viewable(state, user, id).await?;
    let row = repo::row(&state.db, user.id, id).await?.ok_or(AppError::NotFound("Lagu"))?;
    Ok(Json(TrackDetail {
        track: row.to_summary(state.urls()),
        track_no: access.track_no.and_then(|n| u32::try_from(n).ok()),
        fail_reason: access.fail_reason,
        is_owner: access.uploader_id == user.id.0,
        hidden: access.hidden,
    }))
}

async fn list(State(state): State<AppState>, user: AuthUser, Query(q): Query<TrackListQuery>) -> ApiResult<Json<Page<TrackSummary>>> {
    let sort = TrackSort::parse(q.sort.as_deref())?;
    let limit = cursor::limit(q.limit);
    let category = q.category.as_deref().map(str::trim).filter(|c| !c.is_empty());
    let (start, offset) = match (sort, q.cursor.as_deref()) {
        (TrackSort::Recent, Some(c)) => {
            let (at, id) = cursor::decode_time(c)?;
            (Some(ListCursor::Time(at, id)), 0)
        }
        (TrackSort::Recent, None) => (None, 0),
        (TrackSort::Popular, c) => {
            let offset = cursor::decode_offset(c)?;
            (Some(ListCursor::Offset(offset)), offset)
        }
    };
    let rows = repo::list(&state.db, user.id, category, sort, start, limit).await?;
    let (rows, next_cursor) = cursor::split_page(rows, limit, |r| match sort {
        TrackSort::Recent => cursor::encode_time(r.created_at, r.id),
        TrackSort::Popular => cursor::encode_offset(offset + limit),
    });
    Ok(Json(Page { items: nada_db::rows::summaries(&rows, state.urls()), next_cursor }))
}

async fn detail(State(state): State<AppState>, user: AuthUser, Path(id): Path<TrackId>) -> ApiResult<Json<TrackDetail>> {
    load_detail(&state, &user, id).await
}

async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<TrackId>,
    Json(input): Json<TrackMetadataInput>,
) -> ApiResult<Json<TrackDetail>> {
    let track = owned(&state, &user, id).await?;
    let edit = metadata_edit(&input, track.rights_confirmed)?;
    repo::apply_edit(&state.db, id, UserId(track.uploader_id), &edit).await?;
    load_detail(&state, &user, id).await
}

async fn remove(State(state): State<AppState>, user: AuthUser, Path(id): Path<TrackId>) -> ApiResult<Json<api_types::Ok>> {
    let track = owned(&state, &user, id).await?;
    repo::delete(&state.db, id).await?;
    remove_files(&state, id, track.original_key.as_deref(), track.cover_key.as_deref()).await;
    Ok(Json(api_types::Ok::YES))
}

/// Deletes everything stored for a track whose row is already gone. Failures only leave
/// orphan files, so they are logged rather than returned.
pub(crate) async fn remove_files(state: &AppState, id: TrackId, original: Option<&str>, cover: Option<&str>) {
    let audio = format!("audio/{id}");
    for prefix in std::iter::once(audio.as_str()).chain(cover) {
        if let Err(err) = state.store().delete_prefix(prefix).await {
            tracing::warn!(%prefix, %err, "track files not removed");
        }
    }
    if let Some(key) = original
        && let Err(err) = state.store().delete(key).await
    {
        tracing::warn!(%key, %err, "original not removed");
    }
}

async fn playback(State(state): State<AppState>, user: AuthUser, Path(id): Path<TrackId>) -> ApiResult<Json<Playback>> {
    let track = viewable(&state, &user, id).await?;
    if track.status() != TrackStatus::Ready {
        return Err(AppError::conflict("track_not_ready", "Lagu ini masih diproses").into());
    }
    let quality = nada_db::settings::get(&state.db, user.id).await?.audio_quality;
    let (key, kbps) = pick_rendition(quality, track.audio_128_key.as_deref(), track.audio_256_key.as_deref())
        .ok_or_else(|| AppError::internal(format!("ready track {id} has no audio key")))?;
    let (url, expires_at) = state.urls().audio_url(key);
    Ok(Json(Playback {
        url,
        expires_at,
        duration_ms: u32::try_from(track.duration_ms).unwrap_or(0),
        format: "aac".into(),
        bitrate_kbps: kbps,
    }))
}

async fn lyrics(State(state): State<AppState>, user: AuthUser, Path(id): Path<TrackId>) -> ApiResult<Json<Lyrics>> {
    let track = viewable(&state, &user, id).await?;
    let lines = track.lyrics_lrc.as_deref().and_then(|l| lrc::parse_lrc(l).ok()).unwrap_or_default();
    Ok(Json(Lyrics { lrc: track.lyrics_lrc, lines }))
}

async fn waveform(State(state): State<AppState>, user: AuthUser, Path(id): Path<TrackId>) -> ApiResult<Json<Waveform>> {
    let track = viewable(&state, &user, id).await?;
    let peaks = track.waveform.and_then(|w| serde_json::from_value(w).ok()).unwrap_or_default();
    Ok(Json(Waveform { peaks }))
}

async fn put_cover(State(state): State<AppState>, user: AuthUser, Path(id): Path<TrackId>, body: Bytes) -> ApiResult<Json<TrackDetail>> {
    owned(&state, &user, id).await?;
    store_cover(&state, id, body).await?;
    load_detail(&state, &user, id).await
}

/// Resizes an uploaded image into the three cover sizes, points the track at it, and removes
/// the previous version.
pub(crate) async fn store_cover(state: &AppState, id: TrackId, body: Bytes) -> ApiResult<()> {
    if body.is_empty() {
        return Err(AppError::field("cover", "Pilih gambar dulu").into());
    }
    let processed = tokio::task::spawn_blocking(move || nada_media::cover::process(&body))
        .await
        .map_err(AppError::internal)?
        .map_err(|e| AppError::field("cover", e.to_string()))?;
    let prefix = cover_prefix("tracks", id.0, Uuid::now_v7());
    for (size, bytes) in &processed.sizes {
        state.store().save(&cover_size_key(&prefix, *size), bytes).await.map_err(AppError::internal)?;
    }
    let old = repo::set_cover(&state.db, id, &prefix, &processed.color).await?;
    if let Some(old) = old
        && let Err(err) = state.store().delete_prefix(&old).await
    {
        tracing::warn!(prefix = %old, %err, "old cover not removed");
    }
    Ok(())
}
