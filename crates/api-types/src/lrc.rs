//! LRC lyric parsing shared by upload validation (server) and synced lyrics (web).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LyricLine {
    pub time_ms: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LrcError {
    pub line: usize,
    pub message: String,
}

/// Parses `[mm:ss.xx] text` lines. Metadata tags like `[ar:...]` are skipped, a line may
/// carry several timestamps, and the result is sorted by time. Plain text with no timestamps
/// at all is rejected so that unsynced lyrics never masquerade as LRC.
pub fn parse_lrc(input: &str) -> Result<Vec<LyricLine>, LrcError> {
    let mut lines = Vec::new();
    for (i, raw) in input.lines().enumerate() {
        let mut rest = raw.trim();
        if rest.is_empty() {
            continue;
        }
        let mut stamps = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else {
                return Err(LrcError { line: i + 1, message: "kurung ] tidak ditemukan".into() });
            };
            let tag = &stripped[..end];
            rest = stripped[end + 1..].trim_start();
            if let Some(ms) = parse_stamp(tag) {
                stamps.push(ms);
            } else if !tag.contains(':') {
                return Err(LrcError { line: i + 1, message: format!("tag tidak dikenal: [{tag}]") });
            }
        }
        for ms in stamps {
            lines.push(LyricLine { time_ms: ms, text: rest.to_string() });
        }
    }
    if lines.is_empty() {
        return Err(LrcError { line: 0, message: "tidak ada baris bertanda waktu".into() });
    }
    lines.sort_by_key(|l| l.time_ms);
    Ok(lines)
}

fn parse_stamp(tag: &str) -> Option<u32> {
    let (m, s) = tag.split_once(':')?;
    let minutes: u32 = m.trim().parse().ok()?;
    let (secs, frac) = match s.split_once(['.', ':']) {
        Some((a, b)) => (a, b),
        None => (s, "0"),
    };
    let seconds: u32 = secs.trim().parse().ok()?;
    if seconds >= 60 || frac.is_empty() || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let frac_ms = match frac.len() {
        1 => frac.parse::<u32>().ok()? * 100,
        2 => frac.parse::<u32>().ok()? * 10,
        _ => frac[..3].parse::<u32>().ok()?,
    };
    Some(minutes * 60_000 + seconds * 1000 + frac_ms)
}

/// Index of the line active at `position_ms`, if any line has started.
pub fn active_line(lines: &[LyricLine], position_ms: u32) -> Option<usize> {
    let idx = lines.partition_point(|l| l.time_ms <= position_ms);
    idx.checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tags_multi_stamps_and_sorts() {
        let lrc = "[ar:Kala Biru]\n[00:12.50]Teman macet\n[00:05.00][00:20.1]Lagi\n";
        let lines = parse_lrc(lrc).unwrap();
        assert_eq!(lines.iter().map(|l| l.time_ms).collect::<Vec<_>>(), vec![5000, 12500, 20100]);
        assert_eq!(lines[1].text, "Teman macet");
    }

    #[test]
    fn rejects_unsynced_text() {
        assert!(parse_lrc("cuma teks biasa\ntanpa waktu").is_err());
        assert!(parse_lrc("[00:99.00]detik salah").is_err());
    }

    #[test]
    fn active_line_follows_position() {
        let lines = parse_lrc("[00:01.00]a\n[00:03.00]b").unwrap();
        assert_eq!(active_line(&lines, 500), None);
        assert_eq!(active_line(&lines, 1000), Some(0));
        assert_eq!(active_line(&lines, 9000), Some(1));
    }
}
