//! Embedded tags as defaults for what the user did not type. Best effort: unreadable tags
//! mean "no tags", since ffprobe already decided the file is audio.

use std::path::Path;

use lofty::prelude::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_no: Option<u32>,
    pub picture: Option<Vec<u8>>,
}

/// Blocking file IO; call from `tokio::task::spawn_blocking`. The format is sniffed from the
/// content, because originals are stored under extensionless keys.
pub fn read(path: &Path) -> Tags {
    let file = lofty::probe::Probe::open(path).ok().and_then(|p| p.guess_file_type().ok()).and_then(|p| p.read().ok());
    let Some(file) = file else {
        return Tags::default();
    };
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return Tags::default();
    };
    let text = |v: Option<std::borrow::Cow<'_, str>>| v.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    Tags {
        title: text(tag.title()),
        artist: text(tag.artist()),
        album: text(tag.album()),
        track_no: tag.track(),
        picture: tag.pictures().first().map(|p| p.data().to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tags_written_by_ffmpeg_and_ignores_garbage() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("t.mp3");
        let extensionless = dir.path().join("original");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=duration=1"])
            .args(["-metadata", "title=Senja di Braga", "-metadata", "artist=Kala Biru", "-metadata", "album=Pagi", "-metadata", "track=3"])
            .arg(&out)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        std::fs::copy(&out, &extensionless).unwrap();
        let tags = read(&extensionless);
        assert_eq!(tags.title.as_deref(), Some("Senja di Braga"));
        assert_eq!(tags.artist.as_deref(), Some("Kala Biru"));
        assert_eq!(tags.album.as_deref(), Some("Pagi"));
        assert_eq!(tags.track_no, Some(3));

        let junk = dir.path().join("junk.mp3");
        std::fs::write(&junk, b"bukan lagu").unwrap();
        assert_eq!(read(&junk), Tags::default());
    }
}
