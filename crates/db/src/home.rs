//! Repository: Beranda shelves, 7-day charts, and recommendation candidates. `$1` is always the
//! viewer, and every track listing uses `TRACK_LISTED`.

use std::collections::HashMap;

use api_types::{TrackId, UserId};
use nada_core::recommend::Candidate;
use nada_core::AppResult;
use sqlx::PgPool;
use uuid::Uuid;

use crate::admin::CategoryRow;
use crate::db_err;
use crate::rows::{TrackRow, TRACK_LISTED, TRACK_SELECT};
use crate::search::{playlist_sql, PlaylistHitRow};

const PUBLIC_TRACK: &str = "t.status = 'ready' AND t.visibility = 'public' AND NOT t.hidden";

async fn ids(db: &PgPool, sql: String, viewer: UserId, limit: i64) -> AppResult<Vec<Uuid>> {
    sqlx::query_scalar::<_, Uuid>(crate::fragments(sql)).bind(viewer.0).bind(limit).fetch_all(db).await.map_err(db_err)
}

async fn track_rows(db: &PgPool, sql: String, viewer: UserId, limit: i64) -> AppResult<Vec<TrackRow>> {
    sqlx::query_as::<_, TrackRow>(crate::fragments(sql)).bind(viewer.0).bind(limit).fetch_all(db).await.map_err(db_err)
}

pub async fn display_name(db: &PgPool, viewer: UserId) -> AppResult<String> {
    sqlx::query_scalar("SELECT display_name FROM users WHERE id = $1").bind(viewer.0).fetch_one(db).await.map_err(db_err)
}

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

/// True when the viewer can see no track at all: Beranda then shows the upload call to action.
pub async fn nothing_listed(db: &PgPool, viewer: UserId) -> AppResult<bool> {
    sqlx::query_scalar::<_, bool>(crate::fragments(format!("SELECT NOT EXISTS (SELECT 1 FROM tracks t WHERE {TRACK_LISTED})")))
        .bind(viewer.0)
        .fetch_one(db)
        .await
        .map_err(db_err)
}

/// Listed tracks in the order of `ids`; ids no longer listed are skipped.
pub async fn tracks_in_order(db: &PgPool, viewer: UserId, ids: &[Uuid]) -> AppResult<Vec<TrackRow>> {
    let rows = sqlx::query_as::<_, TrackRow>(crate::fragments(format!("{TRACK_SELECT} WHERE t.id = ANY($2) AND {TRACK_LISTED}")))
        .bind(viewer.0)
        .bind(ids)
        .fetch_all(db)
        .await
        .map_err(db_err)?;
    let mut by_id: HashMap<Uuid, TrackRow> = rows.into_iter().map(|r| (r.id, r)).collect();
    Ok(ids.iter().filter_map(|id| by_id.remove(id)).collect())
}

/// Distinct tracks the viewer started, most recent first.
pub async fn recently_played(db: &PgPool, viewer: UserId, limit: i64) -> AppResult<Vec<Uuid>> {
    let sql = format!(
        "SELECT t.id FROM (SELECT track_id, max(created_at) AS last FROM play_events
                            WHERE user_id = $1 AND event = 'start' GROUP BY track_id) p
         JOIN tracks t ON t.id = p.track_id
         WHERE {TRACK_LISTED} ORDER BY p.last DESC, t.id LIMIT $2"
    );
    ids(db, sql, viewer, limit).await
}

/// The viewer's most started tracks of all time.
pub async fn most_played(db: &PgPool, viewer: UserId, limit: i64) -> AppResult<Vec<Uuid>> {
    let sql = format!(
        "SELECT t.id FROM (SELECT track_id, count(*) AS n, max(created_at) AS last FROM play_events
                            WHERE user_id = $1 AND event = 'start' GROUP BY track_id) p
         JOIN tracks t ON t.id = p.track_id
         WHERE {TRACK_LISTED} ORDER BY p.n DESC, p.last DESC, t.id LIMIT $2"
    );
    ids(db, sql, viewer, limit).await
}

pub async fn newest(db: &PgPool, viewer: UserId, limit: i64) -> AppResult<Vec<TrackRow>> {
    let sql = format!("{TRACK_SELECT} WHERE {TRACK_LISTED} ORDER BY t.created_at DESC, t.id DESC LIMIT $2");
    track_rows(db, sql, viewer, limit).await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChartRow {
    pub plays_7d: i64,
    #[sqlx(flatten)]
    pub track: TrackRow,
}

/// Most started listed tracks over the last 7 days, from the hourly `track_stats_7d` view.
pub async fn top_week(db: &PgPool, viewer: UserId, limit: i64) -> AppResult<Vec<ChartRow>> {
    sqlx::query_as::<_, ChartRow>(crate::fragments(format!(
        "SELECT st.plays_7d, tr.*
         FROM track_stats_7d st
         JOIN LATERAL ({TRACK_SELECT} WHERE t.id = st.track_id AND {TRACK_LISTED}) tr ON true
         ORDER BY st.plays_7d DESC, tr.created_at DESC, tr.id
         LIMIT $2"
    )))
    .bind(viewer.0)
    .bind(limit)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// The viewer's own playlists and the ones they saved, last changed first.
pub async fn recent_playlists(db: &PgPool, viewer: UserId, limit: i64) -> AppResult<Vec<PlaylistHitRow>> {
    let sql = playlist_sql(
        "(p.owner_id = $1 OR (p.visibility <> 'private' AND EXISTS (
            SELECT 1 FROM saved_items s WHERE s.user_id = $1 AND s.item_type = 'playlist' AND s.item_id = p.id)))",
        "ORDER BY p.updated_at DESC, p.id LIMIT $2",
    );
    sqlx::query_as::<_, PlaylistHitRow>(crate::fragments(sql)).bind(viewer.0).bind(limit).fetch_all(db).await.map_err(db_err)
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct CandidateRow {
    track_id: Uuid,
    artist_id: Option<Uuid>,
    co_listen: f64,
    artist_affinity: f64,
    category_affinity: f64,
    followed_artist: bool,
    skips: i64,
    plays_7d: i64,
    age_days: f64,
    seed_artist: bool,
    seed_category: bool,
}

/// Most candidates the scorer looks at; the rough pre-order keeps the strongest ones.
const CANDIDATE_POOL: i64 = 400;

/// Listed tracks the viewer has not liked and has not started in the last 24 hours, with the
/// signals `recommend::rank` scores. Co-listeners are the 50 users sharing the most tracks
/// with the viewer over 90 days; only their tracks new to the viewer count, since co-listening
/// is for discovery. A like counts as three plays for artist/category affinity.
pub async fn candidates(db: &PgPool, viewer: UserId, seed: Option<TrackId>) -> AppResult<Vec<Candidate>> {
    let rows = sqlx::query_as::<_, CandidateRow>(crate::fragments(format!(
        "WITH my_starts AS (
            SELECT track_id, count(*)::float8 AS n FROM play_events
            WHERE user_id = $1 AND event = 'start' AND created_at > now() - interval '90 days'
            GROUP BY track_id),
         my_skips AS (
            SELECT track_id, count(*)::bigint AS n FROM play_events
            WHERE user_id = $1 AND event = 'skip' AND created_at > now() - interval '90 days'
            GROUP BY track_id),
         neighbours AS (
            SELECT e.user_id, count(DISTINCT e.track_id)::float8 AS overlap
            FROM play_events e JOIN my_starts m ON m.track_id = e.track_id
            WHERE e.user_id <> $1 AND e.event = 'start' AND e.created_at > now() - interval '90 days'
            GROUP BY e.user_id ORDER BY overlap DESC LIMIT 50),
         co AS (
            SELECT e.track_id, sum(nb.overlap) AS score
            FROM play_events e JOIN neighbours nb ON nb.user_id = e.user_id
            WHERE e.event = 'start' AND e.created_at > now() - interval '90 days'
              AND NOT EXISTS (SELECT 1 FROM my_starts m WHERE m.track_id = e.track_id)
            GROUP BY e.track_id),
         taste AS (
            SELECT track_id, n FROM my_starts
            UNION ALL SELECT track_id, 3.0 FROM liked_tracks WHERE user_id = $1),
         artist_aff AS (
            SELECT t.artist_id, sum(x.n) AS n FROM taste x JOIN tracks t ON t.id = x.track_id
            WHERE t.artist_id IS NOT NULL GROUP BY t.artist_id),
         category_aff AS (
            SELECT t.category_id, sum(x.n) AS n FROM taste x JOIN tracks t ON t.id = x.track_id
            WHERE t.category_id IS NOT NULL GROUP BY t.category_id),
         seed AS (SELECT artist_id, category_id FROM tracks WHERE id = $2)
         SELECT t.id AS track_id, t.artist_id,
                COALESCE(co.score, 0)::float8 AS co_listen,
                COALESCE(aa.n, 0)::float8 AS artist_affinity,
                COALESCE(ca.n, 0)::float8 AS category_affinity,
                EXISTS (SELECT 1 FROM follows f WHERE f.user_id = $1 AND f.artist_id = t.artist_id) AS followed_artist,
                COALESCE(sk.n, 0)::bigint AS skips,
                COALESCE(st.plays_7d, 0)::bigint AS plays_7d,
                (EXTRACT(EPOCH FROM now() - t.created_at) / 86400.0)::float8 AS age_days,
                COALESCE(t.artist_id = (SELECT artist_id FROM seed), false) AS seed_artist,
                COALESCE(t.category_id = (SELECT category_id FROM seed), false) AS seed_category
         FROM tracks t
         LEFT JOIN co ON co.track_id = t.id
         LEFT JOIN artist_aff aa ON aa.artist_id = t.artist_id
         LEFT JOIN category_aff ca ON ca.category_id = t.category_id
         LEFT JOIN my_skips sk ON sk.track_id = t.id
         LEFT JOIN track_stats_7d st ON st.track_id = t.id
         WHERE {TRACK_LISTED}
           AND t.id IS DISTINCT FROM $2
           AND NOT EXISTS (SELECT 1 FROM liked_tracks l WHERE l.user_id = $1 AND l.track_id = t.id)
           AND NOT EXISTS (SELECT 1 FROM play_events e WHERE e.user_id = $1 AND e.track_id = t.id
                             AND e.event = 'start' AND e.created_at > now() - interval '24 hours')
         ORDER BY COALESCE(co.score, 0) + COALESCE(aa.n, 0) + COALESCE(ca.n, 0) + COALESCE(st.plays_7d, 0)
                  + CASE WHEN t.artist_id = (SELECT artist_id FROM seed) THEN 1000 ELSE 0 END DESC,
                  t.created_at DESC
         LIMIT $3"
    )))
    .bind(viewer.0)
    .bind(seed.map(|s| s.0))
    .bind(CANDIDATE_POOL)
    .fetch_all(db)
    .await
    .map_err(db_err)?;
    Ok(rows
        .into_iter()
        .map(|r| Candidate {
            track_id: r.track_id,
            artist_id: r.artist_id,
            co_listen: r.co_listen,
            artist_affinity: r.artist_affinity,
            category_affinity: r.category_affinity,
            followed_artist: r.followed_artist,
            skips: r.skips,
            plays_7d: r.plays_7d,
            age_days: r.age_days,
            seed_artist: r.seed_artist,
            seed_category: r.seed_category,
        })
        .collect())
}
