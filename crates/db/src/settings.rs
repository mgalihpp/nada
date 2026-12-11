//! Per-user settings (`user_settings`, one row per user).

use api_types::*;
use nada_core::AppResult;
use sqlx::PgPool;

use crate::db_err;

#[derive(Debug, Clone, sqlx::FromRow)]
struct SettingsRow {
    theme: String,
    audio_quality: String,
    crossfade_sec: i32,
    normalize_volume: bool,
    autoplay_similar: bool,
    text_size: String,
    reduce_motion: bool,
    private_session: bool,
}

impl SettingsRow {
    fn to_dto(&self) -> Settings {
        Settings {
            theme: Theme::parse(&self.theme).unwrap_or_default(),
            audio_quality: AudioQuality::parse(&self.audio_quality).unwrap_or_default(),
            crossfade_sec: u8::try_from(self.crossfade_sec.clamp(0, 12)).unwrap_or(0),
            normalize_volume: self.normalize_volume,
            autoplay_similar: self.autoplay_similar,
            text_size: TextSize::parse(&self.text_size).unwrap_or_default(),
            reduce_motion: self.reduce_motion,
            private_session: self.private_session,
        }
    }
}

const COLS: &str =
    "theme, audio_quality, crossfade_sec, normalize_volume, autoplay_similar, text_size, reduce_motion, private_session";

pub async fn get(db: &PgPool, user: UserId) -> AppResult<Settings> {
    // Users created outside registration (create-admin) may have no row yet.
    let row = sqlx::query_as::<_, SettingsRow>(crate::fragments(format!(
        "WITH ins AS (INSERT INTO user_settings (user_id) VALUES ($1) ON CONFLICT DO NOTHING RETURNING {COLS})
         SELECT {COLS} FROM ins UNION ALL SELECT {COLS} FROM user_settings WHERE user_id = $1 LIMIT 1"
    )))
    .bind(user.0)
    .fetch_one(db)
    .await
    .map_err(db_err)?;
    Ok(row.to_dto())
}

pub async fn update(db: &PgPool, user: UserId, req: &UpdateSettingsRequest) -> AppResult<Settings> {
    get(db, user).await?;
    let row = sqlx::query_as::<_, SettingsRow>(crate::fragments(format!(
        "UPDATE user_settings SET
            theme = COALESCE($2, theme),
            audio_quality = COALESCE($3, audio_quality),
            crossfade_sec = COALESCE($4, crossfade_sec),
            normalize_volume = COALESCE($5, normalize_volume),
            autoplay_similar = COALESCE($6, autoplay_similar),
            text_size = COALESCE($7, text_size),
            reduce_motion = COALESCE($8, reduce_motion),
            private_session = COALESCE($9, private_session)
         WHERE user_id = $1 RETURNING {COLS}"
    )))
    .bind(user.0)
    .bind(req.theme.map(Theme::as_str))
    .bind(req.audio_quality.map(AudioQuality::as_str))
    .bind(req.crossfade_sec.map(i32::from))
    .bind(req.normalize_volume)
    .bind(req.autoplay_similar)
    .bind(req.text_size.map(TextSize::as_str))
    .bind(req.reduce_motion)
    .bind(req.private_session)
    .fetch_one(db)
    .await
    .map_err(db_err)?;
    Ok(row.to_dto())
}
