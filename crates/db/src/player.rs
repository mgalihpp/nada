//! Repository: synced player state (`player_states`, one row per user).

use api_types::{PlayContext, PlayerStateDto, QueueEntry, RepeatMode, UserId};
use nada_core::{AppError, AppResult};
use sqlx::types::Json;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db_err;
use crate::events::TRACK_VIEWABLE;
use crate::rows::{TrackRow, TRACK_SELECT};

#[derive(Debug, Clone, sqlx::FromRow)]
struct StateRow {
    queue: Json<Vec<QueueEntry>>,
    idx: i32,
    position_ms: i32,
    shuffle: bool,
    repeat: String,
    device_id: String,
    context: Option<Json<PlayContext>>,
    updated_at: OffsetDateTime,
}

impl StateRow {
    fn into_dto(self) -> PlayerStateDto {
        PlayerStateDto {
            queue: self.queue.0,
            idx: u32::try_from(self.idx).unwrap_or(0),
            position_ms: u32::try_from(self.position_ms).unwrap_or(0),
            shuffle: self.shuffle,
            repeat: RepeatMode::parse(&self.repeat).unwrap_or_default(),
            device_id: self.device_id,
            context: self.context.map(|c| c.0),
            updated_at: Some(self.updated_at),
        }
    }
}

pub async fn get(db: &PgPool, user: UserId) -> AppResult<Option<PlayerStateDto>> {
    let row = sqlx::query_as::<_, StateRow>(
        "SELECT queue, idx, position_ms, shuffle, repeat, device_id, context, updated_at
         FROM player_states WHERE user_id = $1",
    )
    .bind(user.0)
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    Ok(row.map(StateRow::into_dto))
}

/// `state.updated_at` is the version token the device last received from the server (the
/// stored `updated_at`, stamped by the database clock), not the device's own clock. A write
/// based on an older version is ignored, so a device that was offline cannot roll back a newer
/// queue; `None` always writes.
pub async fn put(db: &PgPool, user: UserId, state: &PlayerStateDto) -> AppResult<()> {
    let int = |v: u32| i32::try_from(v).map_err(|_| AppError::field("position_ms", "Angka terlalu besar"));
    sqlx::query(
        "INSERT INTO player_states (user_id, queue, idx, position_ms, shuffle, repeat, device_id, context)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (user_id) DO UPDATE SET
            queue = EXCLUDED.queue, idx = EXCLUDED.idx, position_ms = EXCLUDED.position_ms,
            shuffle = EXCLUDED.shuffle, repeat = EXCLUDED.repeat, device_id = EXCLUDED.device_id,
            context = EXCLUDED.context
         WHERE $9::timestamptz IS NULL OR player_states.updated_at <= $9",
    )
    .bind(user.0)
    .bind(Json(&state.queue))
    .bind(int(state.idx)?)
    .bind(int(state.position_ms)?)
    .bind(state.shuffle)
    .bind(state.repeat.as_str())
    .bind(&state.device_id)
    .bind(state.context.as_ref().map(Json))
    .bind(state.updated_at)
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// Queue tracks the user may still open, in no particular order.
pub async fn viewable_tracks(db: &PgPool, user: UserId, ids: &[Uuid]) -> AppResult<Vec<TrackRow>> {
    sqlx::query_as::<_, TrackRow>(crate::fragments(format!(
        "{TRACK_SELECT} WHERE t.id = ANY($2) AND {TRACK_VIEWABLE}"
    )))
    .bind(user.0)
    .bind(ids)
    .fetch_all(db)
    .await
    .map_err(db_err)
}
