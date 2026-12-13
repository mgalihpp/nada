//! Images whose dominant colour is not stored: avatars, artist pictures and playlist covers
//! uploaded before the colour columns existed, and every image after the formula changed.

use nada_core::AppResult;
use sqlx::PgPool;
use uuid::Uuid;

use crate::db_err;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Track,
    Album,
    Avatar,
    Artist,
    Playlist,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Track, Kind::Album, Kind::Avatar, Kind::Artist, Kind::Playlist];

    fn missing_sql(self) -> &'static str {
        match self {
            Kind::Track => "SELECT id, cover_key FROM tracks WHERE cover_key IS NOT NULL AND cover_color IS NULL",
            Kind::Album => "SELECT id, cover_key FROM albums WHERE cover_key IS NOT NULL AND cover_color IS NULL",
            Kind::Avatar => "SELECT id, avatar_key FROM users WHERE avatar_key IS NOT NULL AND avatar_color IS NULL",
            Kind::Artist => "SELECT id, image_key FROM artists WHERE image_key IS NOT NULL AND cover_color IS NULL",
            Kind::Playlist => "SELECT id, cover_key FROM playlists WHERE cover_key IS NOT NULL AND cover_color IS NULL",
        }
    }

    /// Only writes when the image is still the one the colour was read from.
    fn set_sql(self) -> &'static str {
        match self {
            Kind::Track => "UPDATE tracks SET cover_color = $3 WHERE id = $1 AND cover_key = $2",
            Kind::Album => "UPDATE albums SET cover_color = $3 WHERE id = $1 AND cover_key = $2",
            Kind::Avatar => "UPDATE users SET avatar_color = $3 WHERE id = $1 AND avatar_key = $2",
            Kind::Artist => "UPDATE artists SET cover_color = $3 WHERE id = $1 AND image_key = $2",
            Kind::Playlist => "UPDATE playlists SET cover_color = $3 WHERE id = $1 AND cover_key = $2",
        }
    }
}

/// `(row id, image prefix)` of every image of `kind` without a colour.
pub async fn missing(db: &PgPool, kind: Kind) -> AppResult<Vec<(Uuid, String)>> {
    sqlx::query_as(kind.missing_sql()).fetch_all(db).await.map_err(db_err)
}

pub async fn set(db: &PgPool, kind: Kind, id: Uuid, prefix: &str, color: &str) -> AppResult<()> {
    sqlx::query(kind.set_sql()).bind(id).bind(prefix).bind(color).execute(db).await.map_err(db_err)?;
    Ok(())
}
