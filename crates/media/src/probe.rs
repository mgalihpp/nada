//! `ffprobe` decides whether an upload is audio at all and how long it is.

use std::path::Path;

use serde::Deserialize;

use crate::{stderr_tail, MediaError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub duration_ms: u32,
    pub codec: String,
}

#[derive(Deserialize)]
struct Output {
    #[serde(default)]
    streams: Vec<Stream>,
    format: Option<Format>,
}

#[derive(Deserialize)]
struct Stream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    duration: Option<String>,
}

#[derive(Deserialize)]
struct Format {
    duration: Option<String>,
}

pub async fn probe(ffprobe: &str, input: &Path) -> Result<Probe, MediaError> {
    let out = tokio::process::Command::new(ffprobe)
        .args(["-v", "error", "-show_entries", "stream=codec_type,codec_name,duration:format=duration", "-of", "json"])
        .arg(input)
        .output()
        .await?;
    if !out.status.success() {
        tracing::debug!(stderr = %stderr_tail(&out.stderr), "ffprobe rejected input");
        return Err(MediaError::NotAudio);
    }
    parse(&out.stdout)
}

fn parse(json: &[u8]) -> Result<Probe, MediaError> {
    let out: Output = serde_json::from_slice(json).map_err(|e| MediaError::Tool(format!("ffprobe json: {e}")))?;
    let audio = out.streams.iter().find(|s| s.codec_type.as_deref() == Some("audio")).ok_or(MediaError::NotAudio)?;
    let seconds = out
        .format
        .and_then(|f| f.duration)
        .or_else(|| audio.duration.clone())
        .and_then(|d| d.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.0)
        .ok_or(MediaError::NotAudio)?;
    Ok(Probe { duration_ms: (seconds * 1000.0).round().min(f64::from(u32::MAX)) as u32, codec: audio.codec_name.clone().unwrap_or_default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_an_audio_stream_with_duration() {
        let ok = br#"{"streams":[{"codec_type":"video","codec_name":"mjpeg"},{"codec_type":"audio","codec_name":"mp3"}],"format":{"duration":"8.0245"}}"#;
        assert_eq!(parse(ok).unwrap(), Probe { duration_ms: 8025, codec: "mp3".into() });
        let video_only = br#"{"streams":[{"codec_type":"video","codec_name":"ansi"}],"format":{"duration":"1.0"}}"#;
        assert!(matches!(parse(video_only), Err(MediaError::NotAudio)));
        let no_duration = br#"{"streams":[{"codec_type":"audio","codec_name":"mp3"}],"format":{}}"#;
        assert!(matches!(parse(no_duration), Err(MediaError::NotAudio)));
    }

    #[tokio::test]
    async fn probes_real_audio_and_rejects_text() {
        let dir = tempfile::tempdir().unwrap();
        let audio = crate::fixture::sine(dir.path(), "a.mp3", 6);
        let p = probe("ffprobe", &audio).await.unwrap();
        assert!((5_900..=6_200).contains(&p.duration_ms), "{p:?}");
        let fake = dir.path().join("fake.mp3");
        std::fs::write(&fake, "ini bukan lagu, cuma teks biasa\n".repeat(50)).unwrap();
        assert!(matches!(probe("ffprobe", &fake).await, Err(MediaError::NotAudio)));
    }
}
