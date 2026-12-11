//! Audio and image processing: probe, transcode, waveform, tags, covers. Shells out to ffmpeg
//! and ffprobe for audio; uses `lofty` for tags and the `image` crate for covers.
#![forbid(unsafe_code)]

pub mod cover;
pub mod probe;
pub mod tags;
pub mod transcode;
pub mod waveform;

/// Failures of the audio tools. `NotAudio` is the input's fault and never worth retrying;
/// `Tool` and `Io` may be transient (disk full, process killed).
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("not audio")]
    NotAudio,
    #[error("{0}")]
    Tool(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// True when both binaries run. The server refuses to start without them.
pub async fn tools_available(ffmpeg: &str, ffprobe: &str) -> bool {
    async fn runs(bin: &str) -> bool {
        tokio::process::Command::new(bin)
            .arg("-version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .await
            .is_ok_and(|s| s.success())
    }
    runs(ffmpeg).await && runs(ffprobe).await
}

/// Last few lines of a tool's stderr, enough to log without flooding.
fn stderr_tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let lines: Vec<&str> = text.lines().rev().take(3).collect();
    lines.into_iter().rev().collect::<Vec<_>>().join(" | ")
}

#[cfg(test)]
pub(crate) mod fixture {
    use std::path::{Path, PathBuf};

    /// Generates a sine tone with ffmpeg; tests need ffmpeg on PATH like the server does.
    pub fn sine(dir: &Path, name: &str, seconds: u32) -> PathBuf {
        let out = dir.join(name);
        let status = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg(format!("sine=frequency=440:duration={seconds}"))
            .arg(&out)
            .status()
            .expect("ffmpeg runs");
        assert!(status.success());
        out
    }
}
