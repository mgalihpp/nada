//! Repository: uploads. A session owns one `tracks` row from creation; completing it hands the
//! track to the worker through a `process_track` job in the same transaction.

use api_types::{JobKind, TrackId, TrackStatus, UploadId, UserId};
use nada_core::policy::Owned;
use nada_core::{AppError, AppResult};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db_err;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UploadRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub track_id: Uuid,
    pub filename: String,
    pub size_bytes: i64,
    pub mime: String,
    pub bytes_received: i64,
    pub completed_at: Option<OffsetDateTime>,
    pub expires_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub status: String,
    pub fail_reason: Option<String>,
    pub original_key: Option<String>,
    pub cover_key: Option<String>,
}

impl Owned for UploadRow {
    fn owner_id(&self) -> UserId {
        UserId(self.user_id)
    }
}

impl UploadRow {
    pub fn status(&self) -> TrackStatus {
        TrackStatus::parse(&self.status).unwrap_or_default()
    }
}

const UPLOAD_SELECT: &str = "SELECT s.id, s.user_id, s.track_id, s.filename, s.size_bytes, s.mime, s.bytes_received,
       s.completed_at, s.expires_at, s.created_at, t.status, t.fail_reason, t.original_key, t.cover_key
FROM upload_sessions s JOIN tracks t ON t.id = s.track_id";

/// Uploads started in the last 24 hours and the oldest of them.
pub async fn quota(db: &PgPool, user: UserId) -> AppResult<(i64, Option<OffsetDateTime>)> {
    sqlx::query_as::<_, (i64, Option<OffsetDateTime>)>(
        "SELECT count(*), min(created_at) FROM upload_sessions WHERE user_id = $1 AND created_at > now() - interval '24 hours'",
    )
    .bind(user.0)
    .fetch_one(db)
    .await
    .map_err(db_err)
}

pub struct NewUpload<'a> {
    pub user: UserId,
    pub filename: &'a str,
    pub title: &'a str,
    pub size_bytes: u64,
    pub mime: &'a str,
    pub expires_at: OffsetDateTime,
}

pub async fn create(db: &PgPool, new: &NewUpload<'_>) -> AppResult<(UploadId, TrackId)> {
    let track = TrackId(Uuid::now_v7());
    let upload = UploadId(Uuid::now_v7());
    let size = i64::try_from(new.size_bytes).map_err(|_| AppError::PayloadTooLarge)?;
    let mut tx = db.begin().await.map_err(db_err)?;
    sqlx::query(
        "INSERT INTO tracks (id, title, uploader_id, status, visibility, original_key, original_mime, size_bytes)
         VALUES ($1, $2, $3, 'uploading', 'private', $4, $5, $6)",
    )
    .bind(track.0)
    .bind(new.title)
    .bind(new.user.0)
    .bind(nada_core::media::original_key(new.user, track))
    .bind(new.mime)
    .bind(size)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    sqlx::query(
        "INSERT INTO upload_sessions (id, user_id, track_id, filename, size_bytes, mime, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(upload.0)
    .bind(new.user.0)
    .bind(track.0)
    .bind(new.filename)
    .bind(size)
    .bind(new.mime)
    .bind(new.expires_at)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok((upload, track))
}

pub async fn find(db: &PgPool, id: UploadId) -> AppResult<Option<UploadRow>> {
    sqlx::query_as::<_, UploadRow>(crate::fragments(format!("{UPLOAD_SELECT} WHERE s.id = $1")))
        .bind(id.0)
        .fetch_optional(db)
        .await
        .map_err(db_err)
}

/// Newest first, `limit + 1` rows.
pub async fn list_for_user(
    db: &PgPool,
    user: UserId,
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> AppResult<Vec<UploadRow>> {
    let (at, id) = after.unzip();
    sqlx::query_as::<_, UploadRow>(crate::fragments(format!(
        "{UPLOAD_SELECT} WHERE s.user_id = $1 AND ($2::timestamptz IS NULL OR (s.created_at, s.id) < ($2, $3))
         ORDER BY s.created_at DESC, s.id DESC LIMIT $4"
    )))
    .bind(user.0)
    .bind(at)
    .bind(id)
    .bind(limit + 1)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn set_received(db: &PgPool, id: UploadId, bytes: u64) -> AppResult<()> {
    sqlx::query("UPDATE upload_sessions SET bytes_received = $2 WHERE id = $1")
        .bind(id.0)
        .bind(i64::try_from(bytes).unwrap_or(i64::MAX))
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

/// Flips `uploading` to `processing` and queues the job atomically. A second call finds no
/// `uploading` row and returns a conflict instead of queueing twice.
pub async fn complete(db: &PgPool, upload: UploadId, track: TrackId, pending_meta: serde_json::Value) -> AppResult<()> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let res = sqlx::query(
        "UPDATE tracks SET status = 'processing', pending_meta = $2, fail_reason = NULL WHERE id = $1 AND status = 'uploading'",
    )
    .bind(track.0)
    .bind(pending_meta)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if res.rows_affected() != 1 {
        return Err(AppError::conflict("upload_not_open", "Upload ini sudah selesai"));
    }
    sqlx::query("UPDATE upload_sessions SET completed_at = now() WHERE id = $1")
        .bind(upload.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    crate::jobs::enqueue(&mut tx, JobKind::ProcessTrack, serde_json::json!({ "track_id": track.0 })).await?;
    tx.commit().await.map_err(db_err)
}

/// `failed` back to `processing` with a fresh job; the original file is reused.
pub async fn retry(db: &PgPool, track: TrackId) -> AppResult<()> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let res = sqlx::query("UPDATE tracks SET status = 'processing', fail_reason = NULL WHERE id = $1 AND status = 'failed'")
        .bind(track.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    if res.rows_affected() != 1 {
        return Err(AppError::conflict("not_failed", "Hanya upload yang gagal yang bisa diulang"));
    }
    crate::jobs::enqueue(&mut tx, JobKind::ProcessTrack, serde_json::json!({ "track_id": track.0 })).await?;
    tx.commit().await.map_err(db_err)
}

/// Sessions never completed within their lifetime. Deletes their tracks (and, by cascade,
/// the sessions) in one statement and returns exactly the deleted rows, so a `complete` racing
/// with cleanup either wins (row kept) or finds nothing to complete.
pub async fn delete_expired(db: &PgPool) -> AppResult<Vec<UploadRow>> {
    sqlx::query_as::<_, UploadRow>(
        "DELETE FROM tracks t USING upload_sessions s
         WHERE s.track_id = t.id AND s.completed_at IS NULL AND t.status = 'uploading' AND s.expires_at < now()
         RETURNING s.id, s.user_id, s.track_id, s.filename, s.size_bytes, s.mime, s.bytes_received,
                   s.completed_at, s.expires_at, s.created_at, t.status, t.fail_reason, t.original_key, t.cover_key",
    )
    .fetch_all(db)
    .await
    .map_err(db_err)
}
