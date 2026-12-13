//! Repository: tracks. Listing, access checks, metadata edits, artist/album resolution, and
//! the worker's state transitions.

use api_types::{TrackId, TrackStatus, UserId, Visibility};
use nada_core::policy::{Actor, Owned};
use nada_core::tracks::{MetadataEdit, TrackSort};
use nada_core::{normalize, AppError, AppResult};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db_err;
use crate::rows::{TrackRow, TRACK_LISTED, TRACK_SELECT};

/// Everything a handler needs to decide access and serve media, without the joins.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TrackAccess {
    pub id: Uuid,
    pub uploader_id: Uuid,
    pub status: String,
    pub visibility: String,
    pub hidden: bool,
    pub rights_confirmed: bool,
    pub duration_ms: i32,
    pub track_no: Option<i32>,
    pub album_year: Option<i32>,
    pub fail_reason: Option<String>,
    pub original_key: Option<String>,
    pub audio_128_key: Option<String>,
    pub audio_256_key: Option<String>,
    pub cover_key: Option<String>,
    pub waveform: Option<serde_json::Value>,
    pub lyrics_lrc: Option<String>,
}

impl Owned for TrackAccess {
    fn owner_id(&self) -> UserId {
        UserId(self.uploader_id)
    }
}

impl TrackAccess {
    pub fn status(&self) -> TrackStatus {
        TrackStatus::parse(&self.status).unwrap_or_default()
    }

    pub fn can_view(&self, actor: &Actor) -> bool {
        nada_core::policy::can_view(self.owner_id(), Visibility::parse(&self.visibility).unwrap_or_default(), self.hidden, actor)
    }
}

const ACCESS_COLS: &str = "id, uploader_id, status, visibility, hidden, rights_confirmed, duration_ms, track_no, \
                           (SELECT EXTRACT(YEAR FROM al.release_date)::int FROM albums al WHERE al.id = tracks.album_id) AS album_year, fail_reason, \
                           original_key, audio_128_key, audio_256_key, cover_key, waveform, lyrics_lrc";

pub async fn access(db: &PgPool, id: TrackId) -> AppResult<Option<TrackAccess>> {
    sqlx::query_as::<_, TrackAccess>(crate::fragments(format!("SELECT {ACCESS_COLS} FROM tracks WHERE id = $1")))
        .bind(id.0)
        .fetch_optional(db)
        .await
        .map_err(db_err)
}

/// One track as the viewer sees it. Access must already be checked.
pub async fn row(db: &PgPool, viewer: UserId, id: TrackId) -> AppResult<Option<TrackRow>> {
    sqlx::query_as::<_, TrackRow>(crate::fragments(format!("{TRACK_SELECT} WHERE t.id = $2")))
        .bind(viewer.0)
        .bind(id.0)
        .fetch_optional(db)
        .await
        .map_err(db_err)
}

/// Several tracks by id, for upload lists. Access is the caller's (their own uploads).
pub async fn rows_by_ids(db: &PgPool, viewer: UserId, ids: &[Uuid]) -> AppResult<Vec<TrackRow>> {
    sqlx::query_as::<_, TrackRow>(crate::fragments(format!("{TRACK_SELECT} WHERE t.id = ANY($2)")))
        .bind(viewer.0)
        .bind(ids)
        .fetch_all(db)
        .await
        .map_err(db_err)
}

pub enum ListCursor {
    Time(OffsetDateTime, Uuid),
    Offset(i64),
}

/// Listed tracks, `limit + 1` rows so the caller can tell whether another page exists.
pub async fn list(
    db: &PgPool,
    viewer: UserId,
    category: Option<&str>,
    sort: TrackSort,
    cursor: Option<ListCursor>,
    limit: i64,
) -> AppResult<Vec<TrackRow>> {
    let filter = "($2::text IS NULL OR c.slug = $2)";
    match sort {
        TrackSort::Recent => {
            let (at, id) = match cursor {
                Some(ListCursor::Time(at, id)) => (Some(at), Some(id)),
                _ => (None, None),
            };
            sqlx::query_as::<_, TrackRow>(crate::fragments(format!(
                "{TRACK_SELECT} WHERE {TRACK_LISTED} AND {filter}
                 AND ($3::timestamptz IS NULL OR (t.created_at, t.id) < ($3, $4))
                 ORDER BY t.created_at DESC, t.id DESC LIMIT $5"
            )))
            .bind(viewer.0)
            .bind(category)
            .bind(at)
            .bind(id)
            .bind(limit + 1)
            .fetch_all(db)
            .await
            .map_err(db_err)
        }
        TrackSort::Popular => {
            let offset = match cursor {
                Some(ListCursor::Offset(o)) => o,
                _ => 0,
            };
            sqlx::query_as::<_, TrackRow>(crate::fragments(format!(
                "{TRACK_SELECT} WHERE {TRACK_LISTED} AND {filter}
                 ORDER BY t.play_count DESC, t.created_at DESC, t.id DESC LIMIT $3 OFFSET $4"
            )))
            .bind(viewer.0)
            .bind(category)
            .bind(limit + 1)
            .bind(offset)
            .fetch_all(db)
            .await
            .map_err(db_err)
        }
    }
}

/// Finds or creates the artist; "Kala Biru" and "kala  biru" are one row.
pub async fn resolve_artist(conn: &mut PgConnection, name: &str, owner: UserId) -> AppResult<Uuid> {
    let name = normalize::clean(name);
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO artists (id, name, name_normalized, slug, owner_user_id) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (name_normalized) DO UPDATE SET name = artists.name
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(&name)
    .bind(normalize::name_key(&name))
    .bind(normalize::slug(&name))
    .bind(owner.0)
    .fetch_one(conn)
    .await
    .map_err(db_err)
}

/// Finds or creates the album. A `year` sets its release date (1 January of that year);
/// `None` keeps whatever the album already has.
pub async fn resolve_album(conn: &mut PgConnection, artist: Uuid, title: &str, year: Option<i32>) -> AppResult<Uuid> {
    let title = normalize::clean(title);
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO albums (id, title, title_normalized, artist_id, release_date) VALUES ($1, $2, $3, $4, make_date($5::int, 1, 1))
         ON CONFLICT (artist_id, title_normalized) DO UPDATE
         SET title = albums.title, release_date = COALESCE(EXCLUDED.release_date, albums.release_date)
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(&title)
    .bind(normalize::name_key(&title))
    .bind(artist)
    .bind(year)
    .fetch_one(conn)
    .await
    .map_err(db_err)
}

/// Category by slug; an unknown slug is a validation error on `category`.
pub async fn category_id(conn: &mut PgConnection, slug: &str) -> AppResult<Uuid> {
    sqlx::query_scalar::<_, Uuid>("SELECT id FROM categories WHERE slug = $1")
        .bind(slug.trim().to_lowercase())
        .fetch_optional(conn)
        .await
        .map_err(db_err)?
        .ok_or_else(|| AppError::field("category", "Kategori tidak ditemukan"))
}

pub async fn refresh_search(conn: &mut PgConnection, id: TrackId) -> AppResult<()> {
    sqlx::query("SELECT refresh_track_search($1)").bind(id.0).execute(conn).await.map_err(db_err)?;
    Ok(())
}

/// Applies a validated edit. Changing the artist moves the track's album under the new
/// artist (same title), since albums belong to one artist.
pub async fn apply_edit(db: &PgPool, id: TrackId, owner: UserId, edit: &MetadataEdit) -> AppResult<()> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let (current_artist, current_album_id, current_album): (Option<Uuid>, Option<Uuid>, Option<String>) = sqlx::query_as(
        "SELECT t.artist_id, t.album_id, al.title FROM tracks t LEFT JOIN albums al ON al.id = t.album_id WHERE t.id = $1 FOR UPDATE OF t",
    )
    .bind(id.0)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    .ok_or(AppError::NotFound("Lagu"))?;

    let artist = match &edit.artist {
        Some(name) => Some(resolve_artist(&mut tx, name, owner).await?),
        None => current_artist,
    };
    let album_title = match &edit.album {
        Some(title) => title.clone(),
        None if edit.artist.is_some() => current_album,
        None => None,
    };
    let album_changes = edit.album.is_some() || edit.artist.is_some();
    let album = match (album_changes, album_title, artist) {
        (true, Some(title), Some(artist)) => Some(resolve_album(&mut tx, artist, &title, edit.year).await?),
        _ => None,
    };
    // The album stays the same but its year changed.
    if let (false, Some(year), Some(album)) = (album_changes, edit.year, current_album_id) {
        sqlx::query("UPDATE albums SET release_date = make_date($2, 1, 1), updated_at = now() WHERE id = $1")
            .bind(album)
            .bind(year)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    }
    let category = match &edit.category {
        Some(Some(slug)) => Some(Some(category_id(&mut tx, slug).await?)),
        Some(None) => Some(None),
        None => None,
    };

    sqlx::query(
        "UPDATE tracks SET
            title = COALESCE($2, title),
            artist_id = COALESCE($3, artist_id),
            album_id = CASE WHEN $4 THEN $5 ELSE album_id END,
            category_id = CASE WHEN $6 THEN $7 ELSE category_id END,
            track_no = COALESCE($8, track_no),
            lyrics_lrc = CASE WHEN $9 THEN $10 ELSE lyrics_lrc END,
            visibility = COALESCE($11, visibility),
            rights_confirmed = rights_confirmed OR $12
         WHERE id = $1",
    )
    .bind(id.0)
    .bind(edit.title.as_deref())
    .bind(edit.artist.as_ref().and(artist))
    .bind(album_changes)
    .bind(album)
    .bind(category.is_some())
    .bind(category.flatten())
    .bind(edit.track_no.map(|n| n as i32))
    .bind(edit.lyrics_lrc.is_some())
    .bind(edit.lyrics_lrc.clone().flatten())
    .bind(edit.visibility.map(|v| v.as_str()))
    .bind(edit.rights_confirmed)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    refresh_search(&mut tx, id).await?;
    tx.commit().await.map_err(db_err)
}

/// Points the track at a new cover and returns the previous prefix for cleanup.
pub async fn set_cover(db: &PgPool, id: TrackId, prefix: &str, color: &str) -> AppResult<Option<String>> {
    sqlx::query_scalar::<_, Option<String>>(
        "UPDATE tracks t SET cover_key = $2, cover_color = $3 FROM (SELECT cover_key FROM tracks WHERE id = $1 FOR UPDATE) old
         WHERE t.id = $1 RETURNING old.cover_key",
    )
    .bind(id.0)
    .bind(prefix)
    .bind(color)
    .fetch_optional(db)
    .await
    .map_err(db_err)
    .map(Option::flatten)
}

pub async fn delete(db: &PgPool, id: TrackId) -> AppResult<()> {
    sqlx::query("DELETE FROM tracks WHERE id = $1").bind(id.0).execute(db).await.map_err(db_err)?;
    Ok(())
}

// ---------------------------------------------------------------- worker

/// What the pipeline reads before processing.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ProcessInput {
    pub id: Uuid,
    pub uploader_id: Uuid,
    pub status: String,
    pub original_key: Option<String>,
    pub cover_key: Option<String>,
    pub pending_meta: Option<serde_json::Value>,
    pub filename: Option<String>,
}

pub async fn process_input(db: &PgPool, id: TrackId) -> AppResult<Option<ProcessInput>> {
    sqlx::query_as::<_, ProcessInput>(
        "SELECT t.id, t.uploader_id, t.status, t.original_key, t.cover_key, t.pending_meta,
                (SELECT s.filename FROM upload_sessions s WHERE s.track_id = t.id ORDER BY s.created_at DESC LIMIT 1) AS filename
         FROM tracks t WHERE t.id = $1",
    )
    .bind(id.0)
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

/// Pipeline results written in the same transaction that flips the track to `ready`.
pub struct ReadyTrack<'a> {
    pub title: &'a str,
    pub artist_id: Uuid,
    pub album_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub track_no: Option<u32>,
    pub duration_ms: u32,
    pub audio_128_key: &'a str,
    pub audio_256_key: &'a str,
    pub waveform: &'a [u8],
    /// `(prefix, color)` when the pipeline made a cover; `None` keeps the current one.
    pub cover: Option<(&'a str, &'a str)>,
    pub lyrics_lrc: Option<&'a str>,
    pub visibility: Option<Visibility>,
    pub rights_confirmed: bool,
}

pub async fn mark_ready(conn: &mut PgConnection, id: TrackId, t: &ReadyTrack<'_>) -> AppResult<()> {
    sqlx::query(
        "UPDATE tracks SET
            title = $2, artist_id = $3, album_id = $4, category_id = COALESCE($5, category_id),
            track_no = $6, duration_ms = $7, audio_128_key = $8, audio_256_key = $9, waveform = $10,
            cover_key = COALESCE($11, cover_key), cover_color = COALESCE($12, cover_color),
            lyrics_lrc = COALESCE($13, lyrics_lrc), visibility = COALESCE($14, visibility),
            rights_confirmed = rights_confirmed OR $15,
            status = 'ready', fail_reason = NULL, pending_meta = NULL
         WHERE id = $1",
    )
    .bind(id.0)
    .bind(t.title)
    .bind(t.artist_id)
    .bind(t.album_id)
    .bind(t.category_id)
    .bind(t.track_no.map(|n| n as i32))
    .bind(i32::try_from(t.duration_ms).unwrap_or(i32::MAX))
    .bind(t.audio_128_key)
    .bind(t.audio_256_key)
    .bind(serde_json::json!(t.waveform))
    .bind(t.cover.map(|c| c.0))
    .bind(t.cover.map(|c| c.1))
    .bind(t.lyrics_lrc)
    .bind(t.visibility.map(|v| v.as_str()))
    .bind(t.rights_confirmed)
    .execute(conn)
    .await
    .map_err(db_err)?;
    Ok(())
}

pub async fn mark_failed(db: &PgPool, id: TrackId, reason: &str) -> AppResult<()> {
    sqlx::query("UPDATE tracks SET status = 'failed', fail_reason = $2 WHERE id = $1 AND status <> 'ready'")
        .bind(id.0)
        .bind(reason)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}
