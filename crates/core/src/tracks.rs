//! Domain rules: tracks. Metadata edits, visibility, playback rendition, list sorting.

use api_types::validate as v;
use api_types::{AudioQuality, TrackMetadataInput, Visibility};

use crate::error::{AppError, AppResult};
use crate::normalize;

/// `GET /tracks?sort=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackSort {
    Recent,
    Popular,
}

impl TrackSort {
    pub fn parse(sort: Option<&str>) -> AppResult<Self> {
        match sort.unwrap_or("recent") {
            "recent" => Ok(TrackSort::Recent),
            "popular" => Ok(TrackSort::Popular),
            _ => Err(AppError::field("sort", "Urutan harus recent atau popular")),
        }
    }
}

/// A validated metadata edit. `None` leaves a field unchanged; `Some(None)` clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetadataEdit {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<Option<String>>,
    pub category: Option<Option<String>>,
    pub track_no: Option<u32>,
    pub year: Option<i32>,
    pub lyrics_lrc: Option<Option<String>>,
    pub visibility: Option<Visibility>,
    pub rights_confirmed: bool,
}

/// Checks every field of a PATCH or upload-completion body and normalises whitespace.
/// `already_confirmed` is the track's stored rights flag: confirming once is enough.
pub fn metadata_edit(input: &TrackMetadataInput, already_confirmed: bool) -> AppResult<MetadataEdit> {
    let mut checks = vec![
        input.title.as_deref().and_then(|t| v::required_text("title", t, v::TITLE_MAX)),
        input.artist.as_deref().and_then(|a| v::required_text("artist", a, v::TITLE_MAX)),
        input.album.as_deref().and_then(|a| v::optional_text("album", a, v::TITLE_MAX)),
        input.category.as_deref().and_then(|c| v::optional_text("category", c, 60)),
        input.lyrics_lrc.as_deref().and_then(v::lyrics),
        input.year.and_then(|y| v::year("year", y)),
    ];
    if input.track_no.is_some_and(|n| !(1..=999).contains(&n)) {
        checks.push(Some(api_types::error::FieldError::new("track_no", "Nomor lagu 1 sampai 999")));
    }
    if input.visibility == Some(Visibility::Public) && !input.rights_confirmed && !already_confirmed {
        checks.push(Some(api_types::error::FieldError::new("rights_confirmed", "Centang pernyataan hak milik dulu untuk publik")));
    }
    AppError::check(v::collect(checks))?;
    let optional = |s: &Option<String>| s.as_deref().map(|s| normalize::non_empty(Some(s)));
    Ok(MetadataEdit {
        title: input.title.as_deref().map(normalize::clean),
        artist: input.artist.as_deref().map(normalize::clean),
        album: optional(&input.album),
        category: optional(&input.category),
        track_no: input.track_no,
        year: input.year,
        lyrics_lrc: input.lyrics_lrc.as_ref().map(|l| Some(l.trim().to_owned()).filter(|l| !l.is_empty())),
        visibility: input.visibility,
        rights_confirmed: input.rights_confirmed || already_confirmed,
    })
}

/// The rendition for the user's quality setting, falling back to the other one.
pub fn pick_rendition<'a>(quality: AudioQuality, k128: Option<&'a str>, k256: Option<&'a str>) -> Option<(&'a str, u32)> {
    let low = k128.map(|k| (k, 128));
    let high = k256.map(|k| (k, 256));
    match quality {
        AudioQuality::Normal => low.or(high),
        AudioQuality::High => high.or(low),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_needs_rights_once() {
        let input = TrackMetadataInput { visibility: Some(Visibility::Public), ..Default::default() };
        assert!(matches!(metadata_edit(&input, false), Err(AppError::Validation(f)) if f[0].field == "rights_confirmed"));
        assert!(metadata_edit(&input, true).is_ok());
        let confirmed = TrackMetadataInput { rights_confirmed: true, ..input };
        assert!(metadata_edit(&confirmed, false).unwrap().rights_confirmed);
    }

    #[test]
    fn empty_optional_fields_clear_and_blank_title_fails() {
        let edit = metadata_edit(
            &TrackMetadataInput { album: Some("  ".into()), title: Some(" Senja  di Braga ".into()), lyrics_lrc: Some(String::new()), ..Default::default() },
            false,
        )
        .unwrap();
        assert_eq!(edit.album, Some(None));
        assert_eq!(edit.lyrics_lrc, Some(None));
        assert_eq!(edit.title.as_deref(), Some("Senja di Braga"));
        assert_eq!(edit.category, None);
        assert!(metadata_edit(&TrackMetadataInput { title: Some(" ".into()), ..Default::default() }, false).is_err());
        assert!(metadata_edit(&TrackMetadataInput { lyrics_lrc: Some("bukan lrc".into()), ..Default::default() }, false).is_err());
    }

    #[test]
    fn rendition_follows_quality_with_fallback() {
        assert_eq!(pick_rendition(AudioQuality::High, Some("a"), Some("b")), Some(("b", 256)));
        assert_eq!(pick_rendition(AudioQuality::Normal, Some("a"), Some("b")), Some(("a", 128)));
        assert_eq!(pick_rendition(AudioQuality::High, Some("a"), None), Some(("a", 128)));
        assert_eq!(pick_rendition(AudioQuality::Normal, None, None), None);
    }

    #[test]
    fn sort_parses() {
        assert_eq!(TrackSort::parse(None).unwrap(), TrackSort::Recent);
        assert_eq!(TrackSort::parse(Some("popular")).unwrap(), TrackSort::Popular);
        assert!(TrackSort::parse(Some("acak")).is_err());
    }
}
