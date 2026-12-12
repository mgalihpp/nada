//! Admin rules: invite lifetime, category input, account activation.

use api_types::validate as v;
use api_types::{CategoryInput, FieldError, UserId};

use crate::error::{AppError, AppResult};
use crate::normalize;

pub const INVITE_DAYS_DEFAULT: u32 = 7;
pub const INVITE_DAYS_MAX: u32 = 90;
pub const SLUG_MAX: usize = 40;
pub const CATEGORY_NAME_MAX: usize = 40;
pub const CATEGORY_DESCRIPTION_MAX: usize = 200;

pub fn invite_days(requested: Option<u32>) -> AppResult<u32> {
    let days = requested.unwrap_or(INVITE_DAYS_DEFAULT);
    if (1..=INVITE_DAYS_MAX).contains(&days) {
        Ok(days)
    } else {
        Err(AppError::field("days_valid", format!("Masa berlaku 1 sampai {INVITE_DAYS_MAX} hari")))
    }
}

/// Validated category fields, trimmed. Slug is lowercase `a-z0-9-`, no dash at either end.
pub fn category_input(input: &CategoryInput) -> AppResult<CategoryInput> {
    let clean = CategoryInput {
        slug: input.slug.trim().to_owned(),
        name: normalize::clean(&input.name),
        color: input.color.trim().to_uppercase(),
        is_mood: input.is_mood,
        sort_order: input.sort_order,
        description: input.description.as_deref().map(normalize::clean).filter(|d| !d.is_empty()),
    };
    AppError::check(v::collect([
        slug(&clean.slug),
        v::required_text("name", &clean.name, CATEGORY_NAME_MAX),
        color(&clean.color),
        v::optional_text("description", clean.description.as_deref().unwrap_or(""), CATEGORY_DESCRIPTION_MAX),
    ]))?;
    Ok(clean)
}

fn slug(value: &str) -> Option<FieldError> {
    let ok = !value.is_empty()
        && value.len() <= SLUG_MAX
        && value.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !value.starts_with('-')
        && !value.ends_with('-');
    if !ok {
        return Some(FieldError::new("slug", "Slug pakai huruf kecil, angka, dan tanda hubung"));
    }
    let reserved = matches!(crate::catalog::category_kind(value), crate::catalog::CategoryKind::NewUploads | crate::catalog::CategoryKind::MostPlayed);
    reserved.then(|| FieldError::new("slug", "Slug ini dipakai kategori bawaan"))
}

fn color(value: &str) -> Option<FieldError> {
    let ok = value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit());
    (!ok).then(|| FieldError::new("color", "Warna pakai format #RRGGBB"))
}

pub fn require_not_self(me: UserId, target: UserId) -> AppResult<()> {
    if me == target { Err(AppError::field("active", "Kamu nggak bisa menonaktifkan akunmu sendiri")) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_days_default_and_bounds() {
        assert_eq!(invite_days(None).unwrap(), 7);
        assert_eq!(invite_days(Some(90)).unwrap(), 90);
        assert!(invite_days(Some(0)).is_err());
        assert!(invite_days(Some(91)).is_err());
    }

    #[test]
    fn category_rules() {
        let input = |slug: &str, color: &str| CategoryInput {
            slug: slug.into(),
            name: " Dangdut  Koplo ".into(),
            color: color.into(),
            is_mood: false,
            sort_order: 0,
            description: Some("  Buat   joget ".into()),
        };
        let ok = category_input(&input("dangdut-koplo", "#a1b2c3")).unwrap();
        assert_eq!((ok.name.as_str(), ok.color.as_str()), ("Dangdut Koplo", "#A1B2C3"));
        assert_eq!(ok.description.as_deref(), Some("Buat joget"));
        let long = CategoryInput { description: Some("x".repeat(CATEGORY_DESCRIPTION_MAX + 1)), ..input("ok", "#000000") };
        assert!(category_input(&long).is_err());
        for bad in ["Dangdut", "-dangdut", "dang dut", "dangdut-", "", "baru-diunggah", "paling-diputar"] {
            assert!(category_input(&input(bad, "#000000")).is_err(), "{bad}");
        }
        assert!(category_input(&input("ok", "red")).is_err());
    }
}
