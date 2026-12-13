//! Simple rules checked on both sides: the web app for instant messages, the server as the
//! authority. Messages are user-facing Indonesian copy.

use crate::error::FieldError;

pub const USERNAME_MIN: usize = 3;
pub const USERNAME_MAX: usize = 30;
pub const PASSWORD_MIN: usize = 8;
pub const PASSWORD_MAX: usize = 128;
pub const TITLE_MAX: usize = 200;
pub const YEAR_MIN: i32 = 1900;
pub const YEAR_MAX: i32 = 2100;
pub const DESCRIPTION_MAX: usize = 1000;
pub const DISPLAY_NAME_MAX: usize = 60;
pub const LYRICS_MAX: usize = 50_000;
pub const SEARCH_QUERY_MAX: usize = 100;
pub const UPLOAD_MAX_BYTES_DEFAULT: u64 = 100 * 1024 * 1024;
pub const UPLOADS_PER_DAY: i64 = 50;
pub const IMAGE_MAX_BYTES: u64 = 10 * 1024 * 1024;
pub const PAGE_LIMIT_MAX: u32 = 50;
pub const EVENTS_PER_BATCH_MAX: usize = 50;

/// Audio formats the upload accepts, by extension. The server re-checks content with ffprobe.
pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "m4a", "flac", "wav", "ogg"];

const COMMON_PASSWORDS: &[&str] = &[
    "12345678", "123456789", "1234567890", "password", "password1", "qwertyui", "qwerty123",
    "11111111", "00000000", "iloveyou", "sayangku", "rahasia123", "admin123", "abcd1234",
    "12341234", "87654321", "passw0rd", "indonesia", "bismillah", "katasandi",
];

pub fn username(value: &str) -> Option<FieldError> {
    let len = value.chars().count();
    if !(USERNAME_MIN..=USERNAME_MAX).contains(&len) {
        return Some(FieldError::new("username", format!("Username {USERNAME_MIN} sampai {USERNAME_MAX} karakter")));
    }
    if !value.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.') {
        return Some(FieldError::new("username", "Pakai huruf kecil, angka, titik, atau garis bawah"));
    }
    None
}

pub fn email(value: &str) -> Option<FieldError> {
    let ok = value.len() <= 254
        && value.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
        })
        && !value.chars().any(char::is_whitespace);
    (!ok).then(|| FieldError::new("email", "Format email belum benar"))
}

pub fn password(value: &str) -> Option<FieldError> {
    let len = value.chars().count();
    if len < PASSWORD_MIN {
        return Some(FieldError::new("password", format!("Minimal {PASSWORD_MIN} karakter")));
    }
    if len > PASSWORD_MAX {
        return Some(FieldError::new("password", "Kata sandi terlalu panjang"));
    }
    if COMMON_PASSWORDS.contains(&value.to_lowercase().as_str()) {
        return Some(FieldError::new("password", "Kata sandi ini terlalu umum, coba yang lain"));
    }
    None
}

pub fn required_text(field: &str, value: &str, max: usize) -> Option<FieldError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Some(FieldError::new(field, "Wajib diisi"));
    }
    optional_text(field, value, max)
}

pub fn year(field: &str, value: i32) -> Option<FieldError> {
    (!(YEAR_MIN..=YEAR_MAX).contains(&value)).then(|| FieldError::new(field, format!("Tahun {YEAR_MIN} sampai {YEAR_MAX}")))
}

pub fn optional_text(field: &str, value: &str, max: usize) -> Option<FieldError> {
    (value.chars().count() > max).then(|| FieldError::new(field, format!("Maksimal {max} karakter")))
}

pub fn audio_filename(name: &str) -> Option<FieldError> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match ext {
        Some(e) if AUDIO_EXTENSIONS.contains(&e.as_str()) => None,
        _ => Some(FieldError::new("file", "Format belum didukung. Pakai MP3, M4A, FLAC, WAV, atau OGG")),
    }
}

pub fn upload_size(size: u64, max: u64) -> Option<FieldError> {
    if size == 0 {
        return Some(FieldError::new("file", "File kosong"));
    }
    (size > max).then(|| FieldError::new("file", format!("Maksimal {} MB per file", max / 1024 / 1024)))
}

pub fn lyrics(value: &str) -> Option<FieldError> {
    if value.trim().is_empty() {
        return None;
    }
    if value.len() > LYRICS_MAX {
        return Some(FieldError::new("lyrics_lrc", "Lirik terlalu panjang"));
    }
    crate::lrc::parse_lrc(value)
        .err()
        .map(|e| FieldError::new("lyrics_lrc", format!("Format LRC salah di baris {}: {}", e.line, e.message)))
}

/// Collects all failing rules so a form can show every error at once.
pub fn collect(checks: impl IntoIterator<Item = Option<FieldError>>) -> Vec<FieldError> {
    checks.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_rules() {
        assert!(username("stunob").is_none());
        assert!(username("Stunob").is_some());
        assert!(username("ab").is_some());
    }

    #[test]
    fn password_rules() {
        assert!(password("short").is_some());
        assert!(password("password").is_some());
        assert!(password("senja-di-braga-77").is_none());
    }

    #[test]
    fn audio_rules() {
        assert!(audio_filename("lagu.FLAC").is_none());
        assert!(audio_filename("lagu.exe").is_some());
        assert!(upload_size(101 * 1024 * 1024, UPLOAD_MAX_BYTES_DEFAULT).is_some());
    }
}
