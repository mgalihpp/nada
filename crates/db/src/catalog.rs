//! Repository: albums, artists, artist follows, and categories. Every listing here uses
//! `TRACK_LISTED`, so `$1` is always the viewer's user id.

use api_types::*;
use nada_core::media::UrlSigner;
use nada_core::AppResult;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::admin::CategoryRow;
use crate::db_err;
use crate::rows::{TrackRow, TRACK_LISTED, TRACK_SELECT};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ArtistRow {
    pub id: Uuid,
    pub name: String,
    pub image_key: Option<String>,
    pub track_count: i64,
}

impl ArtistRow {
    pub fn to_summary(&self, signer: &dyn UrlSigner) -> ArtistSummary {
        ArtistSummary {
            id: ArtistId(self.id),
            name: self.name.clone(),
            image_url: signer.avatar(self.image_key.as_deref()),
            track_count: self.track_count,
        }
    }
}

// ---------------------------------------------------------------- albums

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AlbumRow {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub year: Option<i32>,
    pub artist_id: Uuid,
    pub artist_name: String,
    pub cover_key: Option<String>,
    pub cover_color: Option<String>,
    pub track_count: i64,
    pub duration_ms: i64,
}

impl AlbumRow {
    pub fn to_summary(&self, signer: &dyn UrlSigner) -> AlbumSummary {
        AlbumSummary {
            id: AlbumId(self.id),
            title: self.title.clone(),
            artist: ArtistRef { id: ArtistId(self.artist_id), name: self.artist_name.clone() },
            cover: signer.cover(self.cover_key.as_deref(), self.cover_color.as_deref()),
            kind: AlbumKind::parse(&self.kind).unwrap_or_default(),
            year: self.year,
            track_count: self.track_count,
        }
    }
}

/// `SELECT <AlbumRow columns><extra> FROM albums al ...`. Counts, length, and the fallback cover
/// (first listed track with art) only use tracks listed for the viewer; callers add
/// `WHERE s.track_count > 0` so albums made only of hidden tracks never show.
pub fn album_select(extra: &str) -> String {
    format!(
        "SELECT al.id, al.title, al.kind, EXTRACT(YEAR FROM al.release_date)::int AS year,
                ar.id AS artist_id, ar.name AS artist_name,
                COALESCE(al.cover_key, tc.cover_key) AS cover_key,
                CASE WHEN al.cover_key IS NULL THEN tc.cover_color ELSE al.cover_color END AS cover_color,
                s.track_count, s.duration_ms{extra}
         FROM albums al JOIN artists ar ON ar.id = al.artist_id
         JOIN LATERAL (SELECT count(*)::bigint AS track_count, COALESCE(sum(t.duration_ms), 0)::bigint AS duration_ms
                       FROM tracks t WHERE t.album_id = al.id AND {TRACK_LISTED}) s ON true
         LEFT JOIN LATERAL (SELECT t.cover_key, t.cover_color FROM tracks t
                            WHERE t.album_id = al.id AND t.cover_key IS NOT NULL AND {TRACK_LISTED}
                            ORDER BY t.track_no NULLS LAST, t.title LIMIT 1) tc ON true"
    )
}

pub async fn album(db: &PgPool, viewer: UserId, id: AlbumId) -> AppResult<Option<AlbumRow>> {
    sqlx::query_as::<_, AlbumRow>(crate::fragments(format!("{} WHERE al.id = $2 AND s.track_count > 0", album_select(""))))
        .bind(viewer.0)
        .bind(id.0)
        .fetch_optional(db)
        .await
        .map_err(db_err)
}

pub async fn album_tracks(db: &PgPool, viewer: UserId, id: AlbumId) -> AppResult<Vec<TrackRow>> {
    sqlx::query_as::<_, TrackRow>(crate::fragments(format!(
        "{TRACK_SELECT} WHERE t.album_id = $2 AND {TRACK_LISTED} ORDER BY t.track_no NULLS LAST, t.title, t.id"
    )))
    .bind(viewer.0)
    .bind(id.0)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// Albums of an artist with at least one listed track, newest first, except `skip`.
pub async fn artist_albums(db: &PgPool, viewer: UserId, artist: ArtistId, skip: Option<AlbumId>, limit: i64) -> AppResult<Vec<AlbumRow>> {
    sqlx::query_as::<_, AlbumRow>(crate::fragments(format!(
        "{} WHERE al.artist_id = $2 AND s.track_count > 0 AND al.id IS DISTINCT FROM $3
         ORDER BY al.release_date DESC NULLS LAST, al.created_at DESC LIMIT $4",
        album_select("")
    )))
    .bind(viewer.0)
    .bind(artist.0)
    .bind(skip.map(|a| a.0))
    .bind(limit)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn album_saved(db: &PgPool, me: UserId, id: AlbumId) -> AppResult<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM saved_items WHERE user_id = $1 AND item_type = 'album' AND item_id = $2)",
    )
    .bind(me.0)
    .bind(id.0)
    .fetch_one(db)
    .await
    .map_err(db_err)
}

// ---------------------------------------------------------------- artists

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ArtistDetailRow {
    pub id: Uuid,
    pub name: String,
    pub bio: Option<String>,
    pub image_key: Option<String>,
    pub cover_color: Option<String>,
    pub track_count: i64,
    pub followers: i64,
    pub plays_7d: i64,
    pub following: bool,
    pub featured_album_id: Option<Uuid>,
}

/// The artist, or `None` when the viewer cannot see any of its tracks: artists are created
/// from uploads, so a private upload must not reveal the name.
pub async fn artist(db: &PgPool, viewer: UserId, id: ArtistId) -> AppResult<Option<ArtistDetailRow>> {
    sqlx::query_as::<_, ArtistDetailRow>(crate::fragments(format!(
        "SELECT ar.id, ar.name, ar.bio, ar.image_key, ar.cover_color, ar.featured_album_id, s.track_count, s.plays_7d,
                (SELECT count(*) FROM follows f WHERE f.artist_id = ar.id)::bigint AS followers,
                EXISTS (SELECT 1 FROM follows f WHERE f.artist_id = ar.id AND f.user_id = $1) AS following
         FROM artists ar
         JOIN LATERAL (SELECT count(*)::bigint AS track_count, COALESCE(sum(st.plays_7d), 0)::bigint AS plays_7d
                       FROM tracks t LEFT JOIN track_stats_7d st ON st.track_id = t.id
                       WHERE t.artist_id = ar.id AND {TRACK_LISTED}) s ON true
         WHERE ar.id = $2 AND s.track_count > 0"
    )))
    .bind(viewer.0)
    .bind(id.0)
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

pub async fn featured_album(db: &PgPool, artist: ArtistId) -> AppResult<Option<Uuid>> {
    sqlx::query_scalar::<_, Option<Uuid>>("SELECT featured_album_id FROM artists WHERE id = $1")
        .bind(artist.0)
        .fetch_optional(db)
        .await
        .map_err(db_err)
        .map(Option::flatten)
}

/// Sets or clears the artist's "Pilihan artis". False when the album is not this artist's.
pub async fn set_featured_album(db: &PgPool, artist: ArtistId, album: Option<AlbumId>) -> AppResult<bool> {
    let done = sqlx::query(
        "UPDATE artists SET featured_album_id = $2, updated_at = now()
         WHERE id = $1 AND ($2::uuid IS NULL OR EXISTS (SELECT 1 FROM albums WHERE id = $2 AND artist_id = $1))",
    )
    .bind(artist.0)
    .bind(album.map(|a| a.0))
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(done.rows_affected() == 1)
}

/// Points the artist at a new image (or none); returns the previous prefix so the caller can delete its files.
pub async fn set_artist_image(db: &PgPool, id: ArtistId, key: Option<&str>, color: Option<&str>) -> AppResult<Option<String>> {
    let row: Option<(Option<String>,)> = sqlx::query_as(
        "UPDATE artists a SET image_key = $2, cover_color = $3, updated_at = now()
         FROM (SELECT image_key FROM artists WHERE id = $1 FOR UPDATE) old
         WHERE a.id = $1 RETURNING old.image_key",
    )
    .bind(id.0)
    .bind(key)
    .bind(color)
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    Ok(row.and_then(|(k,)| k))
}

pub async fn follow_artist(db: &PgPool, me: UserId, artist: ArtistId) -> AppResult<()> {
    sqlx::query("INSERT INTO follows (user_id, artist_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(me.0)
        .bind(artist.0)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

pub async fn unfollow_artist(db: &PgPool, me: UserId, artist: ArtistId) -> AppResult<()> {
    sqlx::query("DELETE FROM follows WHERE user_id = $1 AND artist_id = $2")
        .bind(me.0)
        .bind(artist.0)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

// ---------------------------------------------------------------- ranked track lists

/// Which listed tracks a ranked list covers.
#[derive(Debug, Clone, Copy, Default)]
pub struct TrackScope<'a> {
    pub artist: Option<ArtistId>,
    pub category: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    /// Plays in the last 7 days, then all-time plays.
    Popular,
    Newest,
}

/// One page (`limit + 1` rows) of listed tracks in `rank` order, from `offset`.
pub async fn ranked_tracks(
    db: &PgPool,
    viewer: UserId,
    scope: TrackScope<'_>,
    rank: Rank,
    limit: i64,
    offset: i64,
) -> AppResult<Vec<TrackRow>> {
    let order = match rank {
        Rank::Popular => "COALESCE(st.plays_7d, 0) DESC, t.play_count DESC, t.created_at DESC, t.id DESC",
        Rank::Newest => "t.created_at DESC, t.id DESC",
    };
    sqlx::query_as::<_, TrackRow>(crate::fragments(format!(
        "{TRACK_SELECT} LEFT JOIN track_stats_7d st ON st.track_id = t.id
         WHERE {TRACK_LISTED} AND ($2::uuid IS NULL OR t.artist_id = $2) AND ($3::text IS NULL OR c.slug = $3)
         ORDER BY {order} LIMIT $4 OFFSET $5"
    )))
    .bind(viewer.0)
    .bind(scope.artist.map(|a| a.0))
    .bind(scope.category)
    .bind(limit + 1)
    .bind(offset)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// How many tracks `ranked_tracks` would list for this viewer and category, so a category
/// header's count matches the list under it.
pub async fn listed_track_count(db: &PgPool, viewer: UserId, category: Option<&str>) -> AppResult<i64> {
    sqlx::query_scalar::<_, i64>(crate::fragments(format!(
        "SELECT count(*)::bigint FROM tracks t LEFT JOIN categories c ON c.id = t.category_id
         WHERE {TRACK_LISTED} AND ($2::text IS NULL OR c.slug = $2)"
    )))
    .bind(viewer.0)
    .bind(category)
    .fetch_one(db)
    .await
    .map_err(db_err)
}

// ---------------------------------------------------------------- categories

const PUBLIC_TRACK: &str = "t.status = 'ready' AND t.visibility = 'public' AND NOT t.hidden";

pub async fn categories(db: &PgPool) -> AppResult<Vec<CategoryRow>> {
    sqlx::query_as::<_, CategoryRow>(crate::fragments(format!(
        "SELECT c.id, c.slug, c.name, c.color, c.image_key, c.is_mood, c.description, c.sort_order,
                (SELECT count(*) FROM tracks t WHERE t.category_id = c.id AND {PUBLIC_TRACK})::bigint AS track_count
         FROM categories c ORDER BY c.sort_order, c.name"
    )))
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn category(db: &PgPool, slug: &str) -> AppResult<Option<CategoryRow>> {
    sqlx::query_as::<_, CategoryRow>(crate::fragments(format!(
        "SELECT c.id, c.slug, c.name, c.color, c.image_key, c.is_mood, c.description, c.sort_order,
                (SELECT count(*) FROM tracks t WHERE t.category_id = c.id AND {PUBLIC_TRACK})::bigint AS track_count
         FROM categories c WHERE c.slug = $1"
    )))
    .bind(slug)
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

/// Public tracks overall, for the computed category tiles.
pub async fn public_track_count(db: &PgPool) -> AppResult<i64> {
    sqlx::query_scalar::<_, i64>(crate::fragments(format!("SELECT count(*)::bigint FROM tracks t WHERE {PUBLIC_TRACK}")))
        .fetch_one(db)
        .await
        .map_err(db_err)
}

// ---------------------------------------------------------------- library

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SavedAlbumRow {
    #[sqlx(flatten)]
    pub album: AlbumRow,
    pub saved_at: OffsetDateTime,
}

/// Albums the user saved that still have a track listed for them.
pub async fn saved_albums(db: &PgPool, me: UserId) -> AppResult<Vec<SavedAlbumRow>> {
    sqlx::query_as::<_, SavedAlbumRow>(crate::fragments(format!(
        "{} JOIN saved_items sv ON sv.item_id = al.id AND sv.item_type = 'album' AND sv.user_id = $1
         WHERE s.track_count > 0",
        album_select(", sv.saved_at")
    )))
    .bind(me.0)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FollowedArtistRow {
    #[sqlx(flatten)]
    pub artist: ArtistRow,
    pub followed_at: OffsetDateTime,
}

/// Followed artists that still have a track listed for the user.
pub async fn followed_artists(db: &PgPool, me: UserId) -> AppResult<Vec<FollowedArtistRow>> {
    sqlx::query_as::<_, FollowedArtistRow>(crate::fragments(format!(
        "SELECT ar.id, ar.name, ar.image_key, s.track_count, f.followed_at
         FROM follows f JOIN artists ar ON ar.id = f.artist_id
         JOIN LATERAL (SELECT count(*)::bigint AS track_count FROM tracks t
                       WHERE t.artist_id = ar.id AND {TRACK_LISTED}) s ON true
         WHERE f.user_id = $1 AND s.track_count > 0"
    )))
    .bind(me.0)
    .fetch_all(db)
    .await
    .map_err(db_err)
}
