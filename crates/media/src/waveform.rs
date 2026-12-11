//! Peaks for the seek bar: ffmpeg decodes to low-rate mono PCM, Rust reduces it.

use std::path::Path;

use crate::{stderr_tail, MediaError};

pub const PEAKS: usize = 200;
const SAMPLE_RATE: &str = "8000";

pub async fn peaks(ffmpeg: &str, input: &Path) -> Result<Vec<u8>, MediaError> {
    let out = tokio::process::Command::new(ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(input)
        .args(["-vn", "-ac", "1", "-ar", SAMPLE_RATE, "-f", "s16le", "-acodec", "pcm_s16le", "pipe:1"])
        .output()
        .await?;
    if !out.status.success() {
        return Err(MediaError::Tool(format!("ffmpeg waveform: {}", stderr_tail(&out.stderr))));
    }
    let samples: Vec<i16> = out.stdout.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    Ok(compute(&samples, PEAKS))
}

/// Splits `samples` into `n` buckets and keeps each bucket's peak, scaled so the loudest
/// bucket is 255. Quiet recordings still draw a full-height bar this way.
pub fn compute(samples: &[i16], n: usize) -> Vec<u8> {
    if samples.is_empty() || n == 0 {
        return Vec::new();
    }
    let bucket = samples.len().div_ceil(n);
    let raw: Vec<u32> = samples.chunks(bucket).map(|c| c.iter().map(|s| u32::from(s.unsigned_abs())).max().unwrap_or(0)).collect();
    let top = raw.iter().copied().max().unwrap_or(0).max(1);
    raw.iter().map(|p| (p * 255 / top) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_bucket_peaks_to_255() {
        let samples: Vec<i16> = (0..1000).map(|i| if i < 500 { 100 } else { -i16::MAX }).collect();
        let p = compute(&samples, 10);
        assert_eq!(p.len(), 10);
        assert_eq!(&p[..5], &[0, 0, 0, 0, 0]);
        assert_eq!(&p[5..], &[255; 5]);
        assert!(compute(&[], 200).is_empty());
        assert_eq!(compute(&[1, 2, 3], 200).len(), 3);
    }

    #[tokio::test]
    async fn real_audio_gives_200_peaks() {
        let dir = tempfile::tempdir().unwrap();
        let input = crate::fixture::sine(dir.path(), "in.wav", 6);
        let p = peaks("ffmpeg", &input).await.unwrap();
        assert_eq!(p.len(), PEAKS);
        assert!(p.iter().any(|v| *v > 200));
    }
}
