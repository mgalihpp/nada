//! Domain rules: uploads and the processing pipeline's decisions.

use std::time::Duration;

use api_types::validate as v;
use api_types::{error::FieldError, CreateUploadRequest};
use time::OffsetDateTime;

use crate::error::{AppError, AppResult};
use crate::normalize;

pub const SESSION_TTL: time::Duration = time::Duration::hours(24);
pub const MIN_DURATION_MS: u32 = 5_000;
pub const MAX_DURATION_MS: u32 = 20 * 60 * 1000;
pub const MAX_JOB_ATTEMPTS: i32 = 3;
pub const UNKNOWN_ARTIST: &str = "Tidak diketahui";

/// Where `PUT /uploads/{id}/file` streams before the finished file moves to its original key.
/// Inside the media root so the final rename never crosses a volume.
pub fn upload_temp_key(id: api_types::UploadId) -> String {
    format!("tmp/uploads/{id}.part")
}

/// Browsers on Windows often send no type or `application/octet-stream` for FLAC and M4A, so
/// only clearly non-audio types are refused here. ffprobe is the real check.
pub fn mime_ok(mime: &str) -> bool {
    let mime = mime.trim().to_ascii_lowercase();
    mime.is_empty() || mime.starts_with("audio/") || mime == "application/ogg" || mime == "application/octet-stream" || mime == "video/ogg"
}

pub fn validate_create(req: &CreateUploadRequest, max_bytes: u64) -> AppResult<()> {
    let mime = (!mime_ok(&req.mime)).then(|| FieldError::new("file", "Ini bukan file audio"));
    AppError::check(v::collect([
        v::required_text("filename", &req.filename, 255),
        v::audio_filename(&req.filename),
        v::upload_size(req.size_bytes, max_bytes),
        mime,
    ]))
}

/// 50 uploads per rolling 24 hours. `oldest` is the oldest upload inside the window.
pub fn check_daily_quota(count: i64, oldest: Option<OffsetDateTime>, now: OffsetDateTime) -> AppResult<()> {
    if count < v::UPLOADS_PER_DAY {
        return Ok(());
    }
    let free_at = oldest.map_or(now + time::Duration::hours(1), |o| o + time::Duration::hours(24));
    let secs = (free_at - now).whole_seconds().max(1) as u64;
    Err(AppError::RateLimited { retry_after_secs: secs })
}

/// Title shown while the file is still uploading: the filename without its extension.
pub fn title_from_filename(filename: &str) -> String {
    let stem = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let stem = stem.rsplit_once('.').map_or(stem, |(s, _)| s);
    normalize::non_empty(Some(stem)).unwrap_or_else(|| "Tanpa judul".into()).chars().take(v::TITLE_MAX).collect()
}

/// Why an audio file is refused, as shown to the uploader. `None` means it is fine.
pub fn duration_problem(duration_ms: u32) -> Option<&'static str> {
    if duration_ms < MIN_DURATION_MS {
        Some("Lagunya terlalu pendek, minimal 5 detik")
    } else if duration_ms > MAX_DURATION_MS {
        Some("Lagunya terlalu panjang, maksimal 20 menit")
    } else {
        None
    }
}

pub const NOT_AUDIO: &str = "File ini bukan audio yang bisa diputar. Coba file MP3, M4A, FLAC, WAV, atau OGG lain";
pub const PROCESSING_FAILED: &str = "Lagu gagal diproses. Coba ulang sebentar lagi";

/// Delay before retry number `attempt + 1`: 30 s, 2 min, 8 min.
pub fn retry_delay(attempt: i32) -> Duration {
    let exp = u32::try_from(attempt.clamp(1, 6) - 1).unwrap_or(0);
    Duration::from_secs(30 * 4u64.pow(exp))
}

/// Final metadata: what the user typed wins, embedded tags fill gaps, then fallbacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMeta {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub track_no: Option<u32>,
}

pub struct TagDefaults<'a> {
    pub title: Option<&'a str>,
    pub artist: Option<&'a str>,
    pub album: Option<&'a str>,
    pub track_no: Option<u32>,
}

/// `typed_album` is `Some(None)` when the user cleared the album on purpose.
pub fn resolve_meta(
    typed_title: Option<&str>,
    typed_artist: Option<&str>,
    typed_album: Option<Option<&str>>,
    typed_track_no: Option<u32>,
    tags: &TagDefaults<'_>,
    filename: &str,
) -> ResolvedMeta {
    let pick = |typed: Option<&str>, tag: Option<&str>| normalize::non_empty(typed).or_else(|| normalize::non_empty(tag));
    let cap = |s: String| s.chars().take(v::TITLE_MAX).collect::<String>();
    ResolvedMeta {
        title: cap(pick(typed_title, tags.title).unwrap_or_else(|| title_from_filename(filename))),
        artist: cap(pick(typed_artist, tags.artist).unwrap_or_else(|| UNKNOWN_ARTIST.into())),
        album: match typed_album {
            Some(typed) => normalize::non_empty(typed),
            None => normalize::non_empty(tags.album),
        }
        .map(cap),
        track_no: typed_track_no.or(tags.track_no.filter(|n| (1..=999).contains(n))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(name: &str, size: u64, mime: &str) -> CreateUploadRequest {
        CreateUploadRequest { filename: name.into(), size_bytes: size, mime: mime.into() }
    }

    #[test]
    fn create_rules() {
        assert!(validate_create(&req("lagu.flac", 10, ""), 100).is_ok());
        assert!(validate_create(&req("lagu.mp3", 10, "audio/mpeg"), 100).is_ok());
        assert!(validate_create(&req("lagu.mp3", 101, "audio/mpeg"), 100).is_err());
        assert!(validate_create(&req("lagu.txt", 10, "audio/mpeg"), 100).is_err());
        assert!(validate_create(&req("lagu.mp3", 10, "text/plain"), 100).is_err());
        assert!(validate_create(&req("lagu.mp3", 0, "audio/mpeg"), 100).is_err());
    }

    #[test]
    fn quota_blocks_the_51st() {
        let now = OffsetDateTime::now_utc();
        assert!(check_daily_quota(49, Some(now), now).is_ok());
        let oldest = now - time::Duration::hours(23);
        match check_daily_quota(50, Some(oldest), now) {
            Err(AppError::RateLimited { retry_after_secs }) => assert!((3590..=3600).contains(&retry_after_secs)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn duration_bounds() {
        assert!(duration_problem(4_999).is_some());
        assert!(duration_problem(5_000).is_none());
        assert!(duration_problem(MAX_DURATION_MS).is_none());
        assert!(duration_problem(MAX_DURATION_MS + 1).is_some());
    }

    #[test]
    fn backoff_grows() {
        assert_eq!(retry_delay(1), Duration::from_secs(30));
        assert_eq!(retry_delay(2), Duration::from_secs(120));
        assert!(retry_delay(3) > retry_delay(2));
    }

    #[test]
    fn typed_beats_tags_beats_fallback() {
        let tags = TagDefaults { title: Some("Tag Title"), artist: Some("Tag Artist"), album: Some("Tag Album"), track_no: Some(4) };
        let m = resolve_meta(Some("Judulku"), None, None, None, &tags, "x.mp3");
        assert_eq!((m.title.as_str(), m.artist.as_str(), m.album.as_deref(), m.track_no), ("Judulku", "Tag Artist", Some("Tag Album"), Some(4)));
        let cleared = resolve_meta(None, Some("  "), Some(None), Some(2), &tags, "x.mp3");
        assert_eq!((cleared.artist.as_str(), cleared.album, cleared.track_no), ("Tag Artist", None, Some(2)));
        let none = TagDefaults { title: None, artist: None, album: None, track_no: None };
        let bare = resolve_meta(None, None, None, None, &none, "C:\\musik\\Senja di Braga.mp3");
        assert_eq!((bare.title.as_str(), bare.artist.as_str()), ("Senja di Braga", UNKNOWN_ARTIST));
    }
}
