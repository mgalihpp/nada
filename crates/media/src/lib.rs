//! Audio and image processing: probe, transcode, waveform, covers. Shells out to ffmpeg and
//! ffprobe for audio; uses the `image` crate for covers.
#![forbid(unsafe_code)]

pub mod cover;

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
