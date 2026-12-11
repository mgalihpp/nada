//! One ffmpeg run decodes once, normalises loudness, and writes both AAC renditions.

use std::path::Path;

use crate::{stderr_tail, MediaError};

/// Target loudness for every rendition, close to what streaming services use.
const LOUDNORM: &str = "loudnorm=I=-14:TP=-1.5:LRA=11";

/// `outputs` pairs a bitrate in kbps with its destination. Destinations are written as MP4
/// (M4A) regardless of extension, so callers may write to a `.part` file and rename.
pub async fn aac(ffmpeg: &str, input: &Path, outputs: &[(u32, &Path)]) -> Result<(), MediaError> {
    let labels: Vec<String> = (0..outputs.len()).map(|i| format!("[o{i}]")).collect();
    // loudnorm upsamples to 192 kHz internally; resample back before encoding.
    let filter = format!("[0:a:0]{LOUDNORM},aresample=44100,asplit={}{}", outputs.len(), labels.concat());
    let mut cmd = tokio::process::Command::new(ffmpeg);
    cmd.args(["-v", "error", "-y", "-i"]).arg(input).args(["-filter_complex", &filter]);
    for ((kbps, path), label) in outputs.iter().zip(&labels) {
        cmd.args(["-map", label, "-vn", "-ac", "2", "-c:a", "aac", "-b:a", &format!("{kbps}k")])
            .args(["-movflags", "+faststart", "-f", "mp4"])
            .arg(path);
    }
    let out = cmd.output().await?;
    if out.status.success() {
        Ok(())
    } else {
        Err(MediaError::Tool(format!("ffmpeg transcode: {}", stderr_tail(&out.stderr))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn writes_two_playable_m4a_files() {
        let dir = tempfile::tempdir().unwrap();
        let input = crate::fixture::sine(dir.path(), "in.wav", 6);
        let (a, b) = (dir.path().join("128.part"), dir.path().join("256.part"));
        aac("ffmpeg", &input, &[(128, &a), (256, &b)]).await.unwrap();
        for out in [&a, &b] {
            let p = crate::probe::probe("ffprobe", out).await.unwrap();
            assert_eq!(p.codec, "aac");
            assert!((5_900..=6_200).contains(&p.duration_ms), "{p:?}");
        }
    }
}
