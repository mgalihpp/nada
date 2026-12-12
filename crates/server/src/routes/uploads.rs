//! Uploads: create a session, stream the file to disk, optional cover, complete (queues the
//! worker), status, cancel, retry, and the caller's upload list.

use api_types::validate as v;
use api_types::{CreateUploadRequest, Page, PageQuery, TrackId, TrackMetadataInput, TrackStatus, UploadId, UploadSession, UploadStatus};
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::StreamExt;
use nada_core::policy::{require_owner, require_owner_or_admin};
use nada_core::uploads::{self as rules, upload_temp_key};
use nada_core::{cursor, AppError};
use nada_db::uploads::{self as repo, NewUpload, UploadRow};
use time::OffsetDateTime;
use tokio::io::AsyncWriteExt;

use super::tracks::{remove_files, store_cover};
use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/uploads", post(create))
        .route("/uploads/{id}", get(status).delete(cancel))
        // The limit is counted while streaming, against the session's declared size.
        .route("/uploads/{id}/file", put(put_file).layer(DefaultBodyLimit::disable()))
        .route("/uploads/{id}/cover", put(put_cover).layer(DefaultBodyLimit::max(v::IMAGE_MAX_BYTES as usize)))
        .route("/uploads/{id}/complete", post(complete))
        .route("/uploads/{id}/retry", post(retry))
        .route("/me/uploads", get(mine))
}

/// Upload sessions are never visible to anyone but their owner (and admins where `admin_ok`),
/// so someone else's answers 404 like a missing one instead of revealing that it exists.
async fn session(state: &AppState, id: UploadId, user: &AuthUser, admin_ok: bool) -> ApiResult<UploadRow> {
    let row = repo::find(&state.db, id).await?.ok_or(AppError::NotFound("Upload"))?;
    let actor = user.actor();
    let allowed = if admin_ok { require_owner_or_admin(&row, &actor) } else { require_owner(&row, &actor) };
    allowed.map_err(|_| AppError::NotFound("Upload"))?;
    Ok(row)
}

fn require_open(row: &UploadRow) -> ApiResult<()> {
    if row.status() != TrackStatus::Uploading || row.completed_at.is_some() {
        return Err(AppError::conflict("upload_not_open", "Upload ini sudah selesai").into());
    }
    if row.expires_at < OffsetDateTime::now_utc() {
        return Err(AppError::conflict("upload_expired", "Sesi upload sudah kedaluwarsa, mulai lagi ya").into());
    }
    Ok(())
}

async fn to_statuses(state: &AppState, user: &AuthUser, rows: &[UploadRow]) -> ApiResult<Vec<UploadStatus>> {
    let ready: Vec<_> = rows.iter().filter(|r| r.status() == TrackStatus::Ready).map(|r| r.track_id).collect();
    let tracks = if ready.is_empty() { Vec::new() } else { nada_db::tracks::rows_by_ids(&state.db, user.id, &ready).await? };
    Ok(rows
        .iter()
        .map(|r| UploadStatus {
            id: UploadId(r.id),
            track_id: TrackId(r.track_id),
            filename: r.filename.clone(),
            size_bytes: u64::try_from(r.size_bytes).unwrap_or(0),
            bytes_received: u64::try_from(r.bytes_received).unwrap_or(0),
            status: r.status(),
            fail_reason: r.fail_reason.clone(),
            track: tracks.iter().find(|t| t.id == r.track_id).map(|t| t.to_summary(state.urls())),
            created_at: r.created_at,
        })
        .collect())
}

async fn load_status(state: &AppState, user: &AuthUser, id: UploadId) -> ApiResult<Json<UploadStatus>> {
    let row = session(state, id, user, true).await?;
    let mut list = to_statuses(state, user, std::slice::from_ref(&row)).await?;
    list.pop().map(Json).ok_or_else(|| AppError::NotFound("Upload").into())
}

async fn create(State(state): State<AppState>, user: AuthUser, Json(req): Json<CreateUploadRequest>) -> ApiResult<Json<UploadSession>> {
    let max = state.config.upload_max_bytes;
    rules::validate_create(&req, max)?;
    let (count, oldest) = repo::quota(&state.db, user.id).await?;
    let now = OffsetDateTime::now_utc();
    rules::check_daily_quota(count, oldest, now)?;
    let expires_at = now + rules::SESSION_TTL;
    let (id, track_id) = repo::create(
        &state.db,
        &NewUpload {
            user: user.id,
            filename: req.filename.trim(),
            title: &rules::title_from_filename(&req.filename),
            size_bytes: req.size_bytes,
            mime: req.mime.trim(),
            expires_at,
        },
    )
    .await?;
    Ok(Json(UploadSession { id, track_id, max_bytes: req.size_bytes.min(max), expires_at }))
}

async fn put_file(State(state): State<AppState>, user: AuthUser, Path(id): Path<UploadId>, body: Body) -> ApiResult<Json<UploadStatus>> {
    let row = session(&state, id, &user, false).await?;
    require_open(&row)?;
    let original_key = row.original_key.clone().ok_or_else(|| AppError::internal("upload track has no original key"))?;
    let limit = u64::try_from(row.size_bytes).unwrap_or(0).min(state.config.upload_max_bytes);

    let temp = state.store().local_path(&upload_temp_key(id)).map_err(AppError::internal)?;
    let written = match stream_to_file(body, &temp, limit).await {
        Ok(n) => n,
        Err(err) => {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(err);
        }
    };
    let dest = state.store().local_path(&original_key).map_err(AppError::internal)?;
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(AppError::internal)?;
    }
    tokio::fs::rename(&temp, &dest).await.map_err(AppError::internal)?;
    repo::set_received(&state.db, id, written).await?;
    load_status(&state, &user, id).await
}

/// Writes the body chunk by chunk and stops with 413 as soon as it passes `limit`.
async fn stream_to_file(body: Body, path: &std::path::Path, limit: u64) -> ApiResult<u64> {
    if let Some(dir) = path.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(AppError::internal)?;
    }
    let mut file = tokio::fs::File::create(path).await.map_err(AppError::internal)?;
    let mut stream = body.into_data_stream();
    let mut written: u64 = 0;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| AppError::bad_request("upload_interrupted", "Upload terputus, coba kirim ulang"))?;
        written += chunk.len() as u64;
        if written > limit {
            return Err(AppError::PayloadTooLarge.into());
        }
        file.write_all(&chunk).await.map_err(AppError::internal)?;
    }
    file.flush().await.map_err(AppError::internal)?;
    file.sync_all().await.map_err(AppError::internal)?;
    Ok(written)
}

async fn put_cover(State(state): State<AppState>, user: AuthUser, Path(id): Path<UploadId>, body: Bytes) -> ApiResult<Json<UploadStatus>> {
    let row = session(&state, id, &user, false).await?;
    store_cover(&state, TrackId(row.track_id), body).await?;
    load_status(&state, &user, id).await
}

async fn complete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<UploadId>,
    Json(input): Json<TrackMetadataInput>,
) -> ApiResult<Json<UploadStatus>> {
    let row = session(&state, id, &user, false).await?;
    require_open(&row)?;
    if row.bytes_received != row.size_bytes {
        return Err(AppError::field("file", "File belum terkirim utuh, kirim ulang filenya").into());
    }
    let edit = nada_core::tracks::metadata_edit(&input, false)?;
    if let Some(Some(slug)) = &edit.category {
        let mut conn = state.db.acquire().await?;
        nada_db::tracks::category_id(&mut conn, slug).await?;
    }
    let pending = serde_json::to_value(&input).map_err(AppError::internal)?;
    repo::complete(&state.db, id, TrackId(row.track_id), pending).await?;
    load_status(&state, &user, id).await
}

async fn status(State(state): State<AppState>, user: AuthUser, Path(id): Path<UploadId>) -> ApiResult<Json<UploadStatus>> {
    let row = session(&state, id, &user, true).await?;
    load_status(&state, &user, id).await
}

async fn cancel(State(state): State<AppState>, user: AuthUser, Path(id): Path<UploadId>) -> ApiResult<Json<api_types::Ok>> {
    let row = session(&state, id, &user, true).await?;
    if row.status() == TrackStatus::Ready {
        return Err(AppError::conflict("upload_done", "Lagu sudah siap. Hapus lewat menu lagu ya").into());
    }
    let track = TrackId(row.track_id);
    nada_db::tracks::delete(&state.db, track).await?;
    if let Err(err) = state.store().delete(&upload_temp_key(id)).await {
        tracing::warn!(%id, %err, "upload temp file not removed");
    }
    remove_files(&state, track, row.original_key.as_deref(), row.cover_key.as_deref()).await;
    Ok(Json(api_types::Ok::YES))
}

async fn retry(State(state): State<AppState>, user: AuthUser, Path(id): Path<UploadId>) -> ApiResult<Json<UploadStatus>> {
    let row = session(&state, id, &user, true).await?;
    repo::retry(&state.db, TrackId(row.track_id)).await?;
    load_status(&state, &user, id).await
}

async fn mine(State(state): State<AppState>, user: AuthUser, Query(q): Query<PageQuery>) -> ApiResult<Json<Page<UploadStatus>>> {
    let limit = cursor::limit(q.limit);
    let after = q.cursor.as_deref().map(cursor::decode_time).transpose()?;
    let rows = repo::list_for_user(&state.db, user.id, after, limit).await?;
    let (rows, next_cursor) = cursor::split_page(rows, limit, |r| cursor::encode_time(r.created_at, r.id));
    Ok(Json(Page { items: to_statuses(&state, &user, &rows).await?, next_cursor }))
}
