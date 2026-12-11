//! Row types shared across repositories and their mapping to API DTOs.
//!
//! Convention: in every query built on [`TRACK_SELECT`], `$1` is the viewer's user id
//! (used for the `liked` flag). Add further parameters from `$2`.

use api_types::*;
use nada_core::media::UrlSigner;
use time::OffsetDateTime;
use uuid::Uuid;

pub const TRACK_SELECT: &str = r#"
SELECT t.id, t.title, t.duration_ms, t.track_no, t.status, t.visibility, t.hidden,
       t.cover_key, t.cover_color, t.play_count, t.created_at, t.uploader_id,
       (t.lyrics_lrc IS NOT NULL) AS has_lyrics,
       ar.id AS artist_id, ar.name AS artist_name,
       al.id AS album_id, al.title AS album_title, al.cover_key AS album_cover_key, al.cover_color AS album_cover_color,
       c.slug AS category_slug, c.name AS category_name,
       u.username AS uploader_username, u.display_name AS uploader_display_name, u.avatar_key AS uploader_avatar_key,
       EXISTS (SELECT 1 FROM liked_tracks lt WHERE lt.track_id = t.id AND lt.user_id = $1) AS liked
FROM tracks t
JOIN users u ON u.id = t.uploader_id
LEFT JOIN artists ar ON ar.id = t.artist_id
LEFT JOIN albums al ON al.id = t.album_id
LEFT JOIN categories c ON c.id = t.category_id
"#;

/// Listing predicate: ready, and public or the viewer's own. Uses `$1` as the viewer.
pub const TRACK_LISTED: &str =
    "t.status = 'ready' AND ((t.visibility = 'public' AND NOT t.hidden) OR t.uploader_id = $1)";

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TrackRow {
    pub id: Uuid,
    pub title: String,
    pub duration_ms: i32,
    pub track_no: Option<i32>,
    pub status: String,
    pub visibility: String,
    pub hidden: bool,
    pub cover_key: Option<String>,
    pub cover_color: Option<String>,
    pub play_count: i64,
    pub created_at: OffsetDateTime,
    pub uploader_id: Uuid,
    pub has_lyrics: bool,
    pub artist_id: Option<Uuid>,
    pub artist_name: Option<String>,
    pub album_id: Option<Uuid>,
    pub album_title: Option<String>,
    pub album_cover_key: Option<String>,
    pub album_cover_color: Option<String>,
    pub category_slug: Option<String>,
    pub category_name: Option<String>,
    pub uploader_username: String,
    pub uploader_display_name: String,
    pub uploader_avatar_key: Option<String>,
    pub liked: bool,
}

impl TrackRow {
    pub fn visibility(&self) -> Visibility {
        Visibility::parse(&self.visibility).unwrap_or_default()
    }

    pub fn to_summary(&self, signer: &dyn UrlSigner) -> TrackSummary {
        let (cover_key, cover_color) = match &self.cover_key {
            Some(k) => (Some(k.as_str()), self.cover_color.as_deref()),
            None => (self.album_cover_key.as_deref(), self.album_cover_color.as_deref()),
        };
        TrackSummary {
            id: TrackId(self.id),
            title: self.title.clone(),
            artist: ArtistRef {
                id: ArtistId(self.artist_id.unwrap_or_default()),
                name: self.artist_name.clone().unwrap_or_else(|| "Artis tidak dikenal".into()),
            },
            album: self.album_id.zip(self.album_title.clone()).map(|(id, title)| AlbumRef { id: AlbumId(id), title }),
            duration_ms: self.duration_ms.max(0) as u32,
            cover: signer.cover(cover_key, cover_color),
            category: self
                .category_slug
                .clone()
                .zip(self.category_name.clone())
                .map(|(slug, name)| CategoryRef { slug, name }),
            uploader: UserRef {
                id: UserId(self.uploader_id),
                username: self.uploader_username.clone(),
                display_name: self.uploader_display_name.clone(),
                avatar_url: signer.avatar(self.uploader_avatar_key.as_deref()),
            },
            visibility: self.visibility(),
            status: TrackStatus::parse(&self.status).unwrap_or_default(),
            liked: self.liked,
            has_lyrics: self.has_lyrics,
            play_count: self.play_count,
            created_at: self.created_at,
        }
    }
}

pub fn summaries(rows: &[TrackRow], signer: &dyn UrlSigner) -> Vec<TrackSummary> {
    rows.iter().map(|r| r.to_summary(signer)).collect()
}

pub const USER_REF_COLS: &str = "u.id, u.username, u.display_name, u.avatar_key";

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRefRow {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub avatar_key: Option<String>,
}

impl UserRefRow {
    pub fn to_ref(&self, signer: &dyn UrlSigner) -> UserRef {
        UserRef {
            id: UserId(self.id),
            username: self.username.clone(),
            display_name: self.display_name.clone(),
            avatar_url: signer.avatar(self.avatar_key.as_deref()),
        }
    }
}
