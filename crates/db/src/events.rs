//! Repository: play events and listening history.

use api_types::{PlayEventInput, UserId};
use nada_core::{events as rules, AppResult};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db_err;
use crate::rows::{TrackRow, TRACK_SELECT};

/// Direct-access predicate mirroring `policy::can_view` for a non-admin `$1`: the viewer's own,
/// or public/unlisted and not hidden. Ready tracks only.
pub(crate) const TRACK_VIEWABLE: &str =
    "t.status = 'ready' AND (t.uploader_id = $1 OR (t.visibility <> 'private' AND NOT t.hidden))";

pub async fn private_session(db: &PgPool, user: UserId) -> AppResult<bool> {
    let on: Option<bool> = sqlx::query_scalar("SELECT private_session FROM user_settings WHERE user_id = $1")
        .bind(user.0)
        .fetch_optional(db)
        .await
        .map_err(db_err)?;
    Ok(on.unwrap_or(false))
}

/// Stores events for tracks the user may view (others are dropped) and bumps `play_count`
/// for each stored `start`, in one statement.
pub async fn record(db: &PgPool, user: UserId, events: &[PlayEventInput]) -> AppResult<()> {
    if events.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = events.iter().map(|_| Uuid::now_v7()).collect();
    let tracks: Vec<Uuid> = events.iter().map(|e| e.track_id.0).collect();
    let kinds: Vec<&str> = events.iter().map(|e| e.event.as_str()).collect();
    let positions: Vec<i32> = events.iter().map(|e| rules::position_ms(e.position_ms)).collect();
    let sources: Vec<&str> = events.iter().map(|e| e.source.as_str()).collect();
    sqlx::query(crate::fragments(format!(
        "WITH ins AS (
            INSERT INTO play_events (id, user_id, track_id, event, position_ms, source)
            SELECT e.id, $1, e.track_id, e.event, e.position_ms, e.source
            FROM unnest($2::uuid[], $3::uuid[], $4::text[], $5::int[], $6::text[])
                 WITH ORDINALITY AS e(id, track_id, event, position_ms, source, n)
            JOIN tracks t ON t.id = e.track_id
            WHERE {TRACK_VIEWABLE}
            ORDER BY e.n
            RETURNING track_id, event)
         UPDATE tracks SET play_count = play_count + s.n
         FROM (SELECT track_id, count(*) AS n FROM ins WHERE event = 'start' GROUP BY track_id) s
         WHERE tracks.id = s.track_id"
    )))
    .bind(user.0)
    .bind(ids)
    .bind(tracks)
    .bind(kinds)
    .bind(positions)
    .bind(sources)
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct HistoryRow {
    pub event_id: Uuid,
    pub played_at: OffsetDateTime,
    pub source: String,
    #[sqlx(flatten)]
    pub track: TrackRow,
}

/// Each track once, at its latest `start`, newest first, `limit + 1` rows, for tracks still
/// viewable. The cursor runs over those latest plays, so a track never shows on two pages.
pub async fn history(
    db: &PgPool,
    user: UserId,
    before: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> AppResult<Vec<HistoryRow>> {
    let (at, id) = before.unzip();
    sqlx::query_as::<_, HistoryRow>(crate::fragments(format!(
        "SELECT e.id AS event_id, e.created_at AS played_at, e.source, tr.*
         FROM (SELECT DISTINCT ON (track_id) id, created_at, source, track_id
               FROM play_events
               WHERE user_id = $1 AND event = 'start'
               ORDER BY track_id, created_at DESC, id DESC) e
         JOIN LATERAL ({TRACK_SELECT} WHERE t.id = e.track_id AND {TRACK_VIEWABLE}) tr ON true
         WHERE ($2::timestamptz IS NULL OR (e.created_at, e.id) < ($2, $3))
         ORDER BY e.created_at DESC, e.id DESC
         LIMIT $4"
    )))
    .bind(user.0)
    .bind(at)
    .bind(id)
    .bind(limit + 1)
    .fetch_all(db)
    .await
    .map_err(db_err)
}
