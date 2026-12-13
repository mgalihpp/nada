//! Repository: search (full text + trigram) and recent searches.
//!
//! Search queries share parameters: `$1` viewer, `$2` prefix tsquery text (`senj:* & bra:*`),
//! `$3` normalized query for trigram similarity, `$4` limit, `$5` offset. Lookups by id use
//! `$1` viewer and `$2` ids. Every query filters privacy in SQL.

use api_types::*;
use nada_core::media::{cover_size_key, UrlSigner};
use nada_core::search::{RecentKey, RecentKind, SearchText, RECENT_MAX};
use nada_core::AppResult;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db_err;
use crate::events::TRACK_VIEWABLE;
use crate::rows::{TrackRow, UserRefRow, TRACK_LISTED, TRACK_SELECT, USER_REF_COLS};

const TSQUERY: &str = "to_tsquery('simple', public.nada_norm($2))";

/// One page of a section: rows to show and whether more exist.
pub struct Section<T> {
    pub rows: Vec<T>,
    pub more: bool,
}

fn section<T>(mut rows: Vec<T>, limit: i64) -> Section<T> {
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    Section { rows, more }
}

async fn search_rows<T>(db: &PgPool, sql: String, viewer: UserId, q: &SearchText, limit: i64, offset: i64) -> AppResult<Section<T>>
where
    T: for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    let rows = sqlx::query_as::<_, T>(crate::fragments(sql))
        .bind(viewer.0)
        .bind(&q.tsquery)
        .bind(&q.norm)
        .bind(limit + 1)
        .bind(offset)
        .fetch_all(db)
        .await
        .map_err(db_err)?;
    Ok(section(rows, limit))
}

async fn rows_by_ids<T>(db: &PgPool, sql: String, viewer: UserId, ids: &[Uuid]) -> AppResult<Vec<T>>
where
    T: for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    sqlx::query_as::<_, T>(crate::fragments(sql)).bind(viewer.0).bind(ids).fetch_all(db).await.map_err(db_err)
}

// ---------------------------------------------------------------- tracks

/// Title, artist, album and lyrics through `search_vector`; typos through trigram similarity on
/// title, artist and album. Rank adds 7-day popularity so a hit everyone plays comes first.
fn track_search_sql(only_own: bool) -> String {
    let own = if only_own { "AND t.uploader_id = $1" } else { "" };
    format!(
        "{TRACK_SELECT}
         LEFT JOIN track_stats_7d st ON st.track_id = t.id
         CROSS JOIN LATERAL (SELECT {TSQUERY} AS q) sq
         WHERE {TRACK_LISTED} {own}
           AND (t.search_vector @@ sq.q
                OR public.nada_norm(t.title) % $3
                OR public.nada_norm(ar.name) % $3
                OR public.nada_norm(al.title) % $3)
         ORDER BY COALESCE(ts_rank(t.search_vector, sq.q), 0)
                  + greatest(similarity(public.nada_norm(t.title), $3),
                             0.8 * similarity(public.nada_norm(ar.name), $3),
                             0.6 * similarity(public.nada_norm(al.title), $3), 0)
                  + 0.1 * ln(1 + COALESCE(st.plays_7d, 0)) DESC,
                  t.id
         LIMIT $4 OFFSET $5"
    )
}

pub async fn tracks(db: &PgPool, viewer: UserId, q: &SearchText, only_own: bool, limit: i64, offset: i64) -> AppResult<Section<TrackRow>> {
    search_rows(db, track_search_sql(only_own), viewer, q, limit, offset).await
}

/// Tracks the viewer may still open, in no particular order.
pub async fn tracks_by_ids(db: &PgPool, viewer: UserId, ids: &[Uuid]) -> AppResult<Vec<TrackRow>> {
    rows_by_ids(db, format!("{TRACK_SELECT} WHERE t.id = ANY($2) AND {TRACK_VIEWABLE}"), viewer, ids).await
}

// ---------------------------------------------------------------- artists

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ArtistHitRow {
    pub id: Uuid,
    pub name: String,
    pub image_key: Option<String>,
    pub track_count: i64,
}

impl ArtistHitRow {
    pub fn to_summary(&self, signer: &dyn UrlSigner) -> ArtistSummary {
        ArtistSummary {
            id: ArtistId(self.id),
            name: self.name.clone(),
            image_url: signer.avatar(self.image_key.as_deref()),
            track_count: self.track_count,
        }
    }
}

/// Artists exist because someone uploaded a track, maybe a private one, so an artist only
/// shows when at least one of its tracks is listed for the viewer.
fn artist_sql(filter: &str, tail: &str) -> String {
    format!(
        "SELECT ar.id, ar.name, ar.image_key, s.track_count
         FROM artists ar
         JOIN LATERAL (SELECT count(*)::bigint AS track_count FROM tracks t
                       WHERE t.artist_id = ar.id AND {TRACK_LISTED}) s ON s.track_count > 0
         WHERE {filter} {tail}"
    )
}

pub async fn artists(db: &PgPool, viewer: UserId, q: &SearchText, limit: i64, offset: i64) -> AppResult<Section<ArtistHitRow>> {
    let sql = artist_sql(
        &format!("(to_tsvector('simple', public.nada_norm(ar.name)) @@ {TSQUERY} OR public.nada_norm(ar.name) % $3)"),
        "ORDER BY starts_with(public.nada_norm(ar.name), $3) DESC, similarity(public.nada_norm(ar.name), $3) DESC,
                  s.track_count DESC, ar.id
         LIMIT $4 OFFSET $5",
    );
    search_rows(db, sql, viewer, q, limit, offset).await
}

pub async fn artists_by_ids(db: &PgPool, viewer: UserId, ids: &[Uuid]) -> AppResult<Vec<ArtistHitRow>> {
    rows_by_ids(db, artist_sql("ar.id = ANY($2)", ""), viewer, ids).await
}

// ---------------------------------------------------------------- albums

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AlbumHitRow {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub year: Option<i32>,
    pub artist_id: Uuid,
    pub artist_name: String,
    pub cover_key: Option<String>,
    pub cover_color: Option<String>,
    pub track_count: i64,
}

impl AlbumHitRow {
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

fn album_sql(filter: &str, tail: &str) -> String {
    format!(
        "SELECT al.id, al.title, al.kind, EXTRACT(YEAR FROM al.release_date)::int AS year,
                ar.id AS artist_id, ar.name AS artist_name,
                COALESCE(al.cover_key, tc.cover_key) AS cover_key,
                CASE WHEN al.cover_key IS NULL THEN tc.cover_color ELSE al.cover_color END AS cover_color,
                s.track_count
         FROM albums al JOIN artists ar ON ar.id = al.artist_id
         JOIN LATERAL (SELECT count(*)::bigint AS track_count FROM tracks t
                       WHERE t.album_id = al.id AND {TRACK_LISTED}) s ON s.track_count > 0
         LEFT JOIN LATERAL (SELECT t.cover_key, t.cover_color FROM tracks t
                            WHERE t.album_id = al.id AND t.cover_key IS NOT NULL AND {TRACK_LISTED}
                            ORDER BY t.track_no NULLS LAST, t.title LIMIT 1) tc ON true
         WHERE {filter} {tail}"
    )
}

pub async fn albums(db: &PgPool, viewer: UserId, q: &SearchText, limit: i64, offset: i64) -> AppResult<Section<AlbumHitRow>> {
    let sql = album_sql(
        &format!(
            "(to_tsvector('simple', public.nada_norm(al.title) || ' ' || public.nada_norm(ar.name)) @@ {TSQUERY}
              OR public.nada_norm(al.title) % $3)"
        ),
        "ORDER BY starts_with(public.nada_norm(al.title), $3) DESC, similarity(public.nada_norm(al.title), $3) DESC,
                  s.track_count DESC, al.id
         LIMIT $4 OFFSET $5",
    );
    search_rows(db, sql, viewer, q, limit, offset).await
}

pub async fn albums_by_ids(db: &PgPool, viewer: UserId, ids: &[Uuid]) -> AppResult<Vec<AlbumHitRow>> {
    rows_by_ids(db, album_sql("al.id = ANY($2)", ""), viewer, ids).await
}

// ---------------------------------------------------------------- playlists

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PlaylistHitRow {
    pub id: Uuid,
    pub title: String,
    pub cover_key: Option<String>,
    pub cover_color: Option<String>,
    pub visibility: String,
    pub track_count: i64,
    pub updated_at: OffsetDateTime,
    pub mosaic: Vec<String>,
    pub owner_id: Uuid,
    pub owner_username: String,
    pub owner_display_name: String,
    pub owner_avatar_key: Option<String>,
}

impl PlaylistHitRow {
    pub fn to_summary(&self, signer: &dyn UrlSigner) -> PlaylistSummary {
        PlaylistSummary {
            id: PlaylistId(self.id),
            title: self.title.clone(),
            owner: UserRef {
                id: UserId(self.owner_id),
                username: self.owner_username.clone(),
                display_name: self.owner_display_name.clone(),
                avatar_url: signer.avatar(self.owner_avatar_key.as_deref()),
            },
            cover: signer.cover(self.cover_key.as_deref(), self.cover_color.as_deref()),
            mosaic: self.mosaic.iter().map(|k| signer.image_url(&cover_size_key(k, 300))).collect(),
            color: self.cover_key.as_ref().and(self.cover_color.clone()),
            visibility: Visibility::parse(&self.visibility).unwrap_or_default(),
            track_count: self.track_count,
            updated_at: self.updated_at,
        }
    }
}

/// Counts and mosaic only cover tracks the viewer (`$1`) may open, so they leak nothing.
pub(crate) fn playlist_sql(filter: &str, tail: &str) -> String {
    format!(
        "SELECT p.id, p.title, p.cover_key, p.cover_color, p.visibility, p.updated_at,
                (SELECT count(*) FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
                  WHERE pt.playlist_id = p.id AND {TRACK_VIEWABLE})::bigint AS track_count,
                CASE WHEN p.cover_key IS NULL THEN ARRAY(
                    SELECT COALESCE(t.cover_key, al.cover_key)
                    FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
                    LEFT JOIN albums al ON al.id = t.album_id
                    WHERE pt.playlist_id = p.id AND COALESCE(t.cover_key, al.cover_key) IS NOT NULL AND {TRACK_VIEWABLE}
                    ORDER BY pt.position LIMIT 4) ELSE '{{}}'::text[] END AS mosaic,
                u.id AS owner_id, u.username AS owner_username, u.display_name AS owner_display_name,
                u.avatar_key AS owner_avatar_key
         FROM playlists p JOIN users u ON u.id = p.owner_id
         WHERE {filter} {tail}"
    )
}

pub async fn playlists(db: &PgPool, viewer: UserId, q: &SearchText, limit: i64, offset: i64) -> AppResult<Section<PlaylistHitRow>> {
    let sql = playlist_sql(
        &format!(
            "(p.visibility = 'public' OR p.owner_id = $1)
             AND (to_tsvector('simple', public.nada_norm(p.title)) @@ {TSQUERY} OR public.nada_norm(p.title) % $3)"
        ),
        "ORDER BY starts_with(public.nada_norm(p.title), $3) DESC, similarity(public.nada_norm(p.title), $3) DESC,
                  p.updated_at DESC, p.id
         LIMIT $4 OFFSET $5",
    );
    search_rows(db, sql, viewer, q, limit, offset).await
}

/// Playlists opened by id: unlisted ones work through their link.
pub async fn playlists_by_ids(db: &PgPool, viewer: UserId, ids: &[Uuid]) -> AppResult<Vec<PlaylistHitRow>> {
    rows_by_ids(db, playlist_sql("p.id = ANY($2) AND (p.visibility <> 'private' OR p.owner_id = $1)", ""), viewer, ids).await
}

// ---------------------------------------------------------------- users

fn user_sql(filter: &str, tail: &str) -> String {
    format!("SELECT {USER_REF_COLS} FROM users u WHERE u.is_active AND {filter} {tail}")
}

pub async fn users(db: &PgPool, viewer: UserId, q: &SearchText, limit: i64, offset: i64) -> AppResult<Section<UserRefRow>> {
    let sql = user_sql(
        &format!(
            "(to_tsvector('simple', public.nada_norm(u.username) || ' ' || public.nada_norm(u.display_name)) @@ {TSQUERY}
              OR public.nada_norm(u.username) % $3 OR public.nada_norm(u.display_name) % $3)"
        ),
        "ORDER BY starts_with(public.nada_norm(u.username), $3) DESC,
                  greatest(similarity(public.nada_norm(u.username), $3), similarity(public.nada_norm(u.display_name), $3)) DESC,
                  u.id
         LIMIT $4 OFFSET $5",
    );
    search_rows(db, sql, viewer, q, limit, offset).await
}

pub async fn users_by_ids(db: &PgPool, viewer: UserId, ids: &[Uuid]) -> AppResult<Vec<UserRefRow>> {
    rows_by_ids(db, user_sql("u.id = ANY($2)", ""), viewer, ids).await
}

// ---------------------------------------------------------------- recent searches

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RecentRow {
    pub id: Uuid,
    pub query: Option<String>,
    pub item_type: Option<String>,
    pub item_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
}

impl RecentRow {
    pub fn item(&self) -> Option<(RecentKind, Uuid)> {
        self.item_type.as_deref().and_then(RecentKind::parse).zip(self.item_id)
    }
}

pub async fn recent(db: &PgPool, user: UserId) -> AppResult<Vec<RecentRow>> {
    sqlx::query_as::<_, RecentRow>(
        "SELECT id, query, item_type, item_id, created_at FROM recent_searches
         WHERE user_id = $1 ORDER BY created_at DESC, id DESC LIMIT $2",
    )
    .bind(user.0)
    .bind(RECENT_MAX)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// Moves an existing equal entry to the top instead of duplicating it, and keeps the newest
/// [`RECENT_MAX`].
pub async fn add_recent(db: &PgPool, user: UserId, key: &RecentKey) -> AppResult<RecentRow> {
    let (query, item_type, item_id) = match key {
        RecentKey::Query(q) => (Some(q.as_str()), None, None),
        RecentKey::Item(kind, id) => (None, Some(kind.as_str()), Some(*id)),
    };
    let mut tx = db.begin().await.map_err(db_err)?;
    sqlx::query(
        "DELETE FROM recent_searches WHERE user_id = $1
           AND (public.nada_norm(query) = public.nada_norm($2) OR (item_type = $3 AND item_id = $4))",
    )
    .bind(user.0)
    .bind(query)
    .bind(item_type)
    .bind(item_id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    let row = sqlx::query_as::<_, RecentRow>(
        "INSERT INTO recent_searches (id, user_id, query, item_type, item_id) VALUES ($1, $2, $3, $4, $5)
         RETURNING id, query, item_type, item_id, created_at",
    )
    .bind(Uuid::now_v7())
    .bind(user.0)
    .bind(query)
    .bind(item_type)
    .bind(item_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db_err)?;
    sqlx::query(
        "DELETE FROM recent_searches WHERE user_id = $1 AND id NOT IN (
            SELECT id FROM recent_searches WHERE user_id = $1 ORDER BY created_at DESC, id DESC LIMIT $2)",
    )
    .bind(user.0)
    .bind(RECENT_MAX)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(row)
}

pub async fn clear_recent(db: &PgPool, user: UserId) -> AppResult<()> {
    sqlx::query("DELETE FROM recent_searches WHERE user_id = $1").bind(user.0).execute(db).await.map_err(db_err)?;
    Ok(())
}

/// `false` when the entry does not exist or belongs to someone else.
pub async fn delete_recent(db: &PgPool, user: UserId, id: RecentSearchId) -> AppResult<bool> {
    let done = sqlx::query("DELETE FROM recent_searches WHERE user_id = $1 AND id = $2")
        .bind(user.0)
        .bind(id.0)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(done.rows_affected() > 0)
}
