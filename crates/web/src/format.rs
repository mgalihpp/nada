//! Text formatting for durations, counts and relative dates, in the app's Indonesian copy.

/// `3:58`, `1:02:05`.
pub fn duration(ms: u64) -> String {
    let total = ms / 1000;
    let (h, m, s) = (total / 3600, (total / 60) % 60, total % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Remaining time as the mobile player shows it: `-2:16`.
pub fn remaining(position_ms: u64, duration_ms: u64) -> String {
    format!("-{}", duration(duration_ms.saturating_sub(position_ms)))
}

/// Screen-reader text for a position: `1 menit 42 detik`.
pub fn spoken(ms: u64) -> String {
    let total = ms / 1000;
    let (m, s) = (total / 60, total % 60);
    match (m, s) {
        (0, s) => format!("{s} detik"),
        (m, 0) => format!("{m} menit"),
        (m, s) => format!("{m} menit {s} detik"),
    }
}

/// Total length of a list: `47 mnt`, `1 jam 12 mnt`.
pub fn total(ms: u64) -> String {
    let minutes = (ms + 30_000) / 60_000;
    let (h, m) = (minutes / 60, minutes % 60);
    match (h, m) {
        (0, m) => format!("{m} mnt"),
        (h, 0) => format!("{h} jam"),
        (h, m) => format!("{h} jam {m} mnt"),
    }
}

/// `2.418` with Indonesian thousands separators.
pub fn count(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// `2 hari lalu`, from a difference in seconds.
pub fn ago(seconds: i64) -> String {
    let s = seconds.max(0);
    match s {
        0..60 => "baru saja".into(),
        60..3_600 => format!("{} menit lalu", s / 60),
        3_600..86_400 => format!("{} jam lalu", s / 3_600),
        86_400..604_800 => format!("{} hari lalu", s / 86_400),
        604_800..2_592_000 => format!("{} minggu lalu", s / 604_800),
        2_592_000..31_536_000 => format!("{} bulan lalu", s / 2_592_000),
        _ => format!("{} tahun lalu", s / 31_536_000),
    }
}

/// `128 lagu`.
pub fn songs(n: i64) -> String {
    format!("{} lagu", count(n))
}

/// `8,4 MB`, `640 KB`: file sizes as the upload screen shows them.
pub fn bytes(n: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    if (n as f64) < MB {
        format!("{} KB", (n as f64 / 1024.0).ceil() as u64)
    } else {
        format!("{:.1} MB", n as f64 / MB).replace('.', ",")
    }
}

/// `12 dtk lagi`, `3 mnt lagi`: time left for a transfer.
pub fn eta(seconds: f64) -> String {
    let s = seconds.max(1.0).ceil() as u64;
    if s < 60 { format!("{s} dtk lagi") } else { format!("{} mnt lagi", s.div_ceil(60)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_eta() {
        assert_eq!(bytes(8_808_038), "8,4 MB");
        assert_eq!(bytes(1_000), "1 KB");
        assert_eq!(eta(11.2), "12 dtk lagi");
        assert_eq!(eta(61.0), "2 mnt lagi");
        assert_eq!(eta(0.0), "1 dtk lagi");
    }

    #[test]
    fn durations() {
        assert_eq!(duration(238_000), "3:58");
        assert_eq!(duration(5_000), "0:05");
        assert_eq!(duration(3_725_000), "1:02:05");
        assert_eq!(remaining(102_000, 238_000), "-2:16");
        assert_eq!(remaining(300_000, 238_000), "-0:00");
    }

    #[test]
    fn spoken_and_total() {
        assert_eq!(spoken(102_000), "1 menit 42 detik");
        assert_eq!(spoken(9_000), "9 detik");
        assert_eq!(spoken(120_000), "2 menit");
        assert_eq!(total(47 * 60_000), "47 mnt");
        assert_eq!(total(72 * 60_000), "1 jam 12 mnt");
        assert_eq!(total(120 * 60_000), "2 jam");
    }

    #[test]
    fn counts_and_ago() {
        assert_eq!(count(2418), "2.418");
        assert_eq!(count(1_000_000), "1.000.000");
        assert_eq!(count(12), "12");
        assert_eq!(songs(128), "128 lagu");
        assert_eq!(ago(30), "baru saja");
        assert_eq!(ago(2 * 86_400), "2 hari lalu");
        assert_eq!(ago(8 * 86_400), "1 minggu lalu");
    }
}
