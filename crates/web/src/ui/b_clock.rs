//! Time-of-day greeting for Beranda, from the browser clock and time zone in `platform`.

/// Hour of the day in the user's time zone, 0 to 23.
pub fn local_hour() -> u32 {
    hour_at(crate::platform::now_unix(), crate::platform::a_clock::utc_offset_seconds())
}

fn hour_at(unix: i64, offset: i64) -> u32 {
    ((unix + offset).rem_euclid(86_400) / 3_600) as u32
}

pub fn greeting(hour: u32) -> &'static str {
    match hour {
        4..=10 => "Selamat pagi",
        11..=14 => "Selamat siang",
        15..=17 => "Selamat sore",
        _ => "Selamat malam",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greets_by_part_of_day() {
        assert_eq!(greeting(4), "Selamat pagi");
        assert_eq!(greeting(10), "Selamat pagi");
        assert_eq!(greeting(11), "Selamat siang");
        assert_eq!(greeting(15), "Selamat sore");
        assert_eq!(greeting(17), "Selamat sore");
        assert_eq!(greeting(18), "Selamat malam");
        assert_eq!(greeting(0), "Selamat malam");
        assert_eq!(greeting(3), "Selamat malam");
    }

    #[test]
    fn local_hour_applies_the_offset() {
        // 2026-12-12 10:00 UTC is 17:00 in Jakarta (UTC+7).
        let unix = 1_797_069_600;
        assert_eq!(hour_at(unix, 0), 10);
        assert_eq!(hour_at(unix, 7 * 3600), 17);
        assert_eq!(hour_at(unix, -11 * 3600), 23);
    }
}
