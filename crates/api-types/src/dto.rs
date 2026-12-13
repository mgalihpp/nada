//! Request and response bodies for every `/api/v1` endpoint. Timestamps are RFC 3339.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::enums::*;
use crate::ids::*;

pub type Timestamp = OffsetDateTime;

// ---------------------------------------------------------------- common

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

impl<T> Default for Page<T> {
    fn default() -> Self {
        Self { items: Vec::new(), next_cursor: None }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Cover art in the three sizes the worker produces (64, 300, 640 px). URLs are signed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Cover {
    pub small: String,
    pub medium: String,
    pub large: String,
    /// Dominant colour as `#RRGGBB`, used to tint the mini player and headers.
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UserRef {
    pub id: UserId,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistRef {
    pub id: ArtistId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumRef {
    pub id: AlbumId,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Ok {
    pub ok: bool,
}

impl Ok {
    pub const YES: Ok = Ok { ok: true };
}

// ---------------------------------------------------------------- auth

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RegisterRequest {
    pub email: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub invite_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LoginRequest {
    /// Email or username.
    pub login: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuthResponse {
    pub access_token: String,
    pub expires_in_secs: u64,
    pub user: Me,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AuthConfig {
    /// `true` when registration needs an invite code (`REGISTRATION=invite`).
    pub invite_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ForgotPasswordRequest {
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ResetPasswordRequest {
    pub token: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

// ---------------------------------------------------------------- me / users

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Me {
    pub id: UserId,
    pub email: String,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    pub avatar_url: Option<String>,
    /// The avatar's dominant colour as `#RRGGBB`, for tinting the profile and Lagu Disukai.
    #[serde(default)]
    pub avatar_color: Option<String>,
    pub bio: Option<String>,
    pub onboarded: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdateMeRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UserProfile {
    pub user: UserRef,
    /// The avatar's dominant colour as `#RRGGBB`; `None` without an avatar.
    #[serde(default)]
    pub avatar_color: Option<String>,
    pub bio: Option<String>,
    pub is_me: bool,
    pub following: bool,
    pub stats: ProfileStats,
    pub public_playlists: Vec<PlaylistSummary>,
    pub public_uploads: Vec<TrackSummary>,
    /// Top artists of the last 30 days. Empty unless the profile is your own.
    pub top_artists: Vec<ArtistSummary>,
    /// Top tracks of the last 30 days. Empty unless the profile is your own.
    pub top_tracks: Vec<TrackSummary>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProfileStats {
    pub followers: i64,
    pub following: i64,
    pub public_playlists: i64,
    pub uploads: i64,
    pub minutes_listened_30d: i64,
    pub plays_30d: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Settings {
    pub theme: Theme,
    pub audio_quality: AudioQuality,
    /// 0 turns crossfade off. Max 12.
    pub crossfade_sec: u8,
    pub normalize_volume: bool,
    pub autoplay_similar: bool,
    pub text_size: TextSize,
    pub reduce_motion: bool,
    pub private_session: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            audio_quality: AudioQuality::Normal,
            crossfade_sec: 0,
            normalize_volume: true,
            autoplay_similar: true,
            text_size: TextSize::Default,
            reduce_motion: false,
            private_session: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdateSettingsRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_quality: Option<AudioQuality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crossfade_sec: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalize_volume: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autoplay_similar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_size: Option<TextSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduce_motion: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_session: Option<bool>,
}

/// M04: pick at least three artists after registering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TasteRequest {
    pub artist_ids: Vec<ArtistId>,
}

// ---------------------------------------------------------------- tracks

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TrackSummary {
    pub id: TrackId,
    pub title: String,
    pub artist: ArtistRef,
    pub album: Option<AlbumRef>,
    pub duration_ms: u32,
    pub cover: Option<Cover>,
    pub category: Option<CategoryRef>,
    pub uploader: UserRef,
    pub visibility: Visibility,
    pub status: TrackStatus,
    pub liked: bool,
    pub has_lyrics: bool,
    pub play_count: i64,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TrackDetail {
    #[serde(flatten)]
    pub track: TrackSummary,
    pub track_no: Option<u32>,
    /// Release year of the track's album.
    #[serde(default)]
    pub album_year: Option<i32>,
    pub fail_reason: Option<String>,
    pub is_owner: bool,
    pub hidden: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TrackListQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// `recent` (default) or `popular`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
}

/// PATCH /tracks/{id}. Upload completion uses the same fields.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TrackMetadataInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_no: Option<u32>,
    /// Release year of the album. Ignored when the track has no album.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyrics_lrc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
    /// Required `true` when switching to `public`: "Saya pemilik hak lagu ini".
    #[serde(default)]
    pub rights_confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Playback {
    pub url: String,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub expires_at: Timestamp,
    pub duration_ms: u32,
    pub format: String,
    pub bitrate_kbps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Waveform {
    /// About 200 peaks, 0 to 255.
    pub peaks: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Lyrics {
    pub lrc: Option<String>,
    pub lines: Vec<crate::lrc::LyricLine>,
}

// ---------------------------------------------------------------- catalog

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CategoryRef {
    pub slug: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Category {
    pub id: CategoryId,
    pub slug: String,
    pub name: String,
    pub color: String,
    pub image_url: Option<String>,
    pub is_mood: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
    pub track_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CategoryPage {
    pub category: Category,
    pub tracks: Page<TrackSummary>,
    pub playlists: Vec<PlaylistSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistSummary {
    pub id: ArtistId,
    pub name: String,
    pub image_url: Option<String>,
    pub track_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Artist {
    pub id: ArtistId,
    pub name: String,
    pub bio: Option<String>,
    pub image_url: Option<String>,
    pub cover_color: Option<String>,
    pub track_count: i64,
    pub followers: i64,
    pub plays_7d: i64,
    pub following: bool,
    pub top_tracks: Vec<TrackSummary>,
    pub albums: Vec<AlbumSummary>,
    /// "Pilihan artis" picked by hand; `None` means the newest album is shown.
    #[serde(default)]
    pub featured_album: Option<AlbumId>,
}

/// PUT /artists/{id}/featured. `None` goes back to showing the newest album.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SetFeaturedAlbumRequest {
    pub album_id: Option<AlbumId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumSummary {
    pub id: AlbumId,
    pub title: String,
    pub artist: ArtistRef,
    pub cover: Option<Cover>,
    pub kind: AlbumKind,
    pub year: Option<i32>,
    pub track_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Album {
    #[serde(flatten)]
    pub album: AlbumSummary,
    pub duration_ms: u64,
    pub saved: bool,
    /// This album is its artist's "Pilihan artis".
    #[serde(default)]
    pub featured: bool,
    pub tracks: Vec<TrackSummary>,
    pub more_by_artist: Vec<AlbumSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ChartQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ChartEntry {
    pub rank: u32,
    pub plays_7d: i64,
    pub track: TrackSummary,
}

// ---------------------------------------------------------------- home

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Home {
    pub greeting_name: String,
    pub moods: Vec<Category>,
    pub quick_picks: Vec<TrackSummary>,
    pub shelves: Vec<Shelf>,
    pub categories: Vec<Category>,
    /// True when there are no visible tracks yet: Beranda shows the upload call to action.
    pub is_empty: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Shelf {
    /// `continue`, `top_week`, `new_uploads`, `for_you`, `recent_playlists`, `liked_artists`.
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub items: ShelfItems,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", content = "items", rename_all = "snake_case")]
pub enum ShelfItems {
    Tracks(Vec<TrackSummary>),
    Playlists(Vec<PlaylistSummary>),
    Albums(Vec<AlbumSummary>),
    Artists(Vec<ArtistSummary>),
}

// ---------------------------------------------------------------- search

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SearchQuery {
    pub q: String,
    #[serde(default, rename = "type")]
    pub kind: SearchType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SearchHit {
    Track(TrackSummary),
    Artist(ArtistSummary),
    Album(AlbumSummary),
    Playlist(PlaylistSummary),
    User(UserRef),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SearchResults {
    pub query: String,
    pub top: Option<SearchHit>,
    pub tracks: Page<TrackSummary>,
    pub artists: Page<ArtistSummary>,
    pub albums: Page<AlbumSummary>,
    pub playlists: Page<PlaylistSummary>,
    pub uploads: Page<TrackSummary>,
    pub users: Page<UserRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RecentSearch {
    pub id: RecentSearchId,
    pub query: Option<String>,
    pub item: Option<SearchHit>,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecentSearchInput {
    Query { query: String },
    Track { id: TrackId },
    Artist { id: ArtistId },
    Album { id: AlbumId },
    Playlist { id: PlaylistId },
    User { id: UserId },
}

// ---------------------------------------------------------------- playlists

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlaylistSummary {
    pub id: PlaylistId,
    pub title: String,
    pub owner: UserRef,
    /// Uploaded cover, or up to four track covers for a mosaic.
    pub cover: Option<Cover>,
    pub mosaic: Vec<String>,
    /// Header tint: the uploaded cover's colour, or the first mosaic track's.
    #[serde(default)]
    pub color: Option<String>,
    pub visibility: Visibility,
    pub track_count: i64,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlaylistTrack {
    pub position: f64,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub added_at: Timestamp,
    pub added_by: Option<UserRef>,
    pub track: TrackSummary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Playlist {
    #[serde(flatten)]
    pub playlist: PlaylistSummary,
    pub description: Option<String>,
    pub duration_ms: u64,
    pub is_owner: bool,
    pub saved: bool,
    #[serde(default)]
    pub category: Option<CategoryRef>,
    pub tracks: Vec<PlaylistTrack>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreatePlaylistRequest {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub visibility: Option<Visibility>,
    #[serde(default)]
    pub track_ids: Vec<TrackId>,
    /// Category slug, so the playlist shows up on that category page when public.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdatePlaylistRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
    /// Category slug; an empty string clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlaylistTracksRequest {
    pub track_ids: Vec<TrackId>,
    /// On add only: one position per id, to put removed tracks back where they were (Undo).
    /// Empty appends at the end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positions: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AddTracksResponse {
    pub added: Vec<TrackId>,
    /// Already in the playlist, skipped.
    pub skipped: Vec<TrackId>,
}

/// Move `track_id` so it sits right after `after` (or first when `after` is `None`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ReorderRequest {
    pub track_id: TrackId,
    pub after: Option<TrackId>,
}

// ---------------------------------------------------------------- library

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LibraryQuery {
    #[serde(default, rename = "type")]
    pub filter: LibraryFilter,
    #[serde(default)]
    pub sort: LibrarySort,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LibraryItem {
    LikedSongs { count: i64 },
    Uploads { count: i64 },
    Playlist { playlist: PlaylistSummary, pinned: bool },
    Album { album: AlbumSummary },
    Artist { artist: ArtistSummary },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Library {
    pub items: Vec<LibraryItem>,
}

// ---------------------------------------------------------------- uploads

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateUploadRequest {
    pub filename: String,
    pub size_bytes: u64,
    pub mime: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UploadSession {
    pub id: UploadId,
    pub track_id: TrackId,
    pub max_bytes: u64,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub expires_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UploadStatus {
    pub id: UploadId,
    pub track_id: TrackId,
    pub filename: String,
    pub size_bytes: u64,
    pub bytes_received: u64,
    pub status: TrackStatus,
    pub fail_reason: Option<String>,
    pub track: Option<TrackSummary>,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub created_at: Timestamp,
}

// ---------------------------------------------------------------- events & player sync

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlayEventInput {
    pub track_id: TrackId,
    pub event: PlayEventKind,
    pub position_ms: u32,
    pub source: PlaySource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct EventBatch {
    pub events: Vec<PlayEventInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct QueueEntry {
    pub track_id: TrackId,
    /// `true` for songs the user added ("Kamu tambahkan"), `false` for the context ("Berikutnya dari").
    pub user_added: bool,
    /// Position in the context's original order, so a shuffled queue can be unshuffled
    /// after a reload. Absent for user-added entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_pos: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlayContext {
    pub source: PlaySource,
    pub label: String,
    /// Route to go back to the context, e.g. `/playlist/<id>`.
    pub href: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlayerStateDto {
    pub queue: Vec<QueueEntry>,
    pub idx: u32,
    pub position_ms: u32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub device_id: String,
    pub context: Option<PlayContext>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = DateTime))]
    pub updated_at: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlayerStateResponse {
    pub state: Option<PlayerStateDto>,
    /// Tracks referenced by the queue, so the client can render it without extra calls.
    pub tracks: Vec<TrackSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct HistoryEntry {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub played_at: Timestamp,
    pub source: PlaySource,
    pub track: TrackSummary,
}

// ---------------------------------------------------------------- admin

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateInviteRequest {
    #[serde(default)]
    pub days_valid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Invite {
    pub id: InviteId,
    /// Only present right after creation; the server keeps a hash.
    pub code: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub created_at: Timestamp,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = DateTime))]
    pub expires_at: Timestamp,
    pub used_by: Option<UserRef>,
}

/// One row of the admin user list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AdminUser {
    #[serde(flatten)]
    pub user: Me,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct HideTrackRequest {
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SetUserActiveRequest {
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CategoryInput {
    pub slug: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub is_mood: bool,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub description: Option<String>,
}

// ---------------------------------------------------------------- system

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Health {
    pub ok: bool,
    pub database: bool,
    pub ffmpeg: bool,
    pub version: String,
}
