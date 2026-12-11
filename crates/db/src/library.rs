//! Repository: liked tracks and the Koleksi (saved albums and playlists, own playlists).

use api_types::*;
use nada_core::policy::Actor;
use nada_core::AppResult;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db_err;
use crate::playlists::{playlist_select, PlaylistRow, TRACK_VIEWABLE};

// ---------------------------------------------------------------- likes

pub async fn like(db: &PgPool, me: UserId, track: TrackId) -> AppResult<()> {
    sqlx::query("INSERT INTO liked_tracks (user_id, track_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(me.0)
        .bind(track.0)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

pub async fn unlike(db: &PgPool, me: UserId, track: TrackId) -> AppResult<()> {
    sqlx::query("DELETE FROM liked_tracks WHERE user_id = $1 AND track_id = $2")
        .bind(me.0)
        .bind(track.0)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

/// One page (`limit + 1` rows) of liked tracks the user may still view, newest like first,
/// strictly after the `(liked_at, track_id)` cursor.
pub async fn liked_page(
    db: &PgPool,
    me: &Actor,
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> AppResult<Vec<(Uuid, OffsetDateTime)>> {
    let (at, id) = after.unzip();
    sqlx::query_as::<_, (Uuid, OffsetDateTime)>(crate::fragments(format!(
        "SELECT lt.track_id, lt.liked_at FROM liked_tracks lt JOIN tracks t ON t.id = lt.track_id
         WHERE lt.user_id = $1 AND {TRACK_VIEWABLE}
           AND ($3::timestamptz IS NULL OR (lt.liked_at, lt.track_id) < ($3, $4))
         ORDER BY lt.liked_at DESC, lt.track_id DESC LIMIT $5"
    )))
    .bind(me.id.0)
    .bind(me.is_admin())
    .bind(at)
    .bind(id)
    .bind(limit + 1)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct Counts {
    pub liked: i64,
    pub uploads: i64,
}

/// Liked tracks still viewable, and every own upload whatever its state.
pub async fn counts(db: &PgPool, me: &Actor) -> AppResult<Counts> {
    sqlx::query_as::<_, Counts>(crate::fragments(format!(
        "SELECT (SELECT count(*) FROM liked_tracks lt JOIN tracks t ON t.id = lt.track_id
                  WHERE lt.user_id = $1 AND {TRACK_VIEWABLE})::bigint AS liked,
                (SELECT count(*) FROM tracks t WHERE t.uploader_id = $1)::bigint AS uploads"
    )))
    .bind(me.id.0)
    .bind(me.is_admin())
    .fetch_one(db)
    .await
    .map_err(db_err)
}

// ---------------------------------------------------------------- saved items

pub async fn save(db: &PgPool, me: UserId, kind: LibraryKind, id: Uuid) -> AppResult<()> {
    sqlx::query("INSERT INTO saved_items (user_id, item_type, item_id) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(me.0)
        .bind(kind.as_str())
        .bind(id)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

pub async fn unsave(db: &PgPool, me: UserId, kind: LibraryKind, id: Uuid) -> AppResult<()> {
    sqlx::query("DELETE FROM saved_items WHERE user_id = $1 AND item_type = $2 AND item_id = $3")
        .bind(me.0)
        .bind(kind.as_str())
        .bind(id)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LibraryPlaylistRow {
    #[sqlx(flatten)]
    pub playlist: PlaylistRow,
    pub added_at: OffsetDateTime,
    pub pinned: bool,
}

/// Own playlists plus saved playlists of others that the user may still view.
pub async fn playlists(db: &PgPool, me: &Actor) -> AppResult<Vec<LibraryPlaylistRow>> {
    sqlx::query_as::<_, LibraryPlaylistRow>(crate::fragments(format!(
        "{}, COALESCE(sv.saved_at, p.created_at) AS added_at, COALESCE(sv.pinned, false) AS pinned
         FROM playlists p JOIN users u ON u.id = p.owner_id
         LEFT JOIN saved_items sv ON sv.item_id = p.id AND sv.item_type = 'playlist' AND sv.user_id = $1
         WHERE p.owner_id = $1 OR (sv.user_id IS NOT NULL AND (p.visibility <> 'private' OR $2))",
        playlist_select()
    )))
    .bind(me.id.0)
    .bind(me.is_admin())
    .fetch_all(db)
    .await
    .map_err(db_err)
}
