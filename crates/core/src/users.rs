//! Own-account rules: profile edits, settings, taste onboarding, user follows.

use api_types::validate as v;
use api_types::{ArtistId, FieldError, UpdateMeRequest, UpdateSettingsRequest, UserId};

use crate::error::{AppError, AppResult};
use crate::normalize;

pub const BIO_MAX: usize = 300;
pub const CROSSFADE_MAX: u8 = 12;
pub const TASTE_MIN: usize = 3;
pub const TASTE_MAX: usize = 50;

/// A validated profile edit. `bio: Some(None)` clears the bio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileEdit {
    pub display_name: Option<String>,
    pub username: Option<String>,
    pub bio: Option<Option<String>>,
}

pub fn profile_edit(req: &UpdateMeRequest) -> AppResult<ProfileEdit> {
    let display_name = req.display_name.as_deref().map(normalize::clean);
    let username = req.username.as_deref().map(|u| u.trim().to_lowercase());
    let bio = req.bio.as_deref().map(|b| Some(b.trim().to_owned()).filter(|b| !b.is_empty()));
    AppError::check(v::collect([
        display_name.as_deref().and_then(|d| v::required_text("display_name", d, v::DISPLAY_NAME_MAX)),
        username.as_deref().and_then(v::username),
        bio.as_ref().and_then(|b| b.as_deref()).and_then(|b| v::optional_text("bio", b, BIO_MAX)),
    ]))?;
    Ok(ProfileEdit { display_name, username, bio })
}

pub fn settings_edit(req: &UpdateSettingsRequest) -> AppResult<()> {
    AppError::check(v::collect([req
        .crossfade_sec
        .filter(|s| *s > CROSSFADE_MAX)
        .map(|_| FieldError::new("crossfade_sec", format!("Crossfade 0 sampai {CROSSFADE_MAX} detik")))]))
}

/// Distinct artist ids, in the order picked. Fails when fewer than [`TASTE_MIN`].
pub fn taste_ids(ids: &[ArtistId]) -> AppResult<Vec<ArtistId>> {
    let mut out: Vec<ArtistId> = Vec::with_capacity(ids.len());
    for id in ids {
        if !out.contains(id) {
            out.push(*id);
        }
    }
    if out.len() > TASTE_MAX {
        return Err(AppError::field("artist_ids", format!("Maksimal {TASTE_MAX} artis")));
    }
    require_taste_count(out.len())?;
    Ok(out)
}

pub fn require_taste_count(n: usize) -> AppResult<()> {
    if n < TASTE_MIN {
        Err(AppError::field("artist_ids", format!("Pilih minimal {TASTE_MIN} artis")))
    } else {
        Ok(())
    }
}

pub fn require_not_self(me: UserId, target: UserId) -> AppResult<()> {
    if me == target { Err(AppError::field("username", "Kamu nggak bisa mengikuti diri sendiri")) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn profile_edit_normalizes_and_validates() {
        let edit = profile_edit(&UpdateMeRequest {
            display_name: Some("  Rina   Senja ".into()),
            username: Some(" RINA_s ".into()),
            bio: Some("   ".into()),
        })
        .unwrap();
        assert_eq!(edit.display_name.as_deref(), Some("Rina Senja"));
        assert_eq!(edit.username.as_deref(), Some("rina_s"));
        assert_eq!(edit.bio, Some(None));

        let err = profile_edit(&UpdateMeRequest {
            display_name: Some(" ".into()),
            username: Some("a!".into()),
            bio: Some("x".repeat(301)),
        });
        match err {
            Err(AppError::Validation(f)) => {
                let fields: Vec<_> = f.iter().map(|e| e.field.as_str()).collect();
                assert_eq!(fields, ["display_name", "username", "bio"]);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(profile_edit(&UpdateMeRequest::default()).unwrap(), ProfileEdit::default());
    }

    #[test]
    fn crossfade_bounds() {
        let req = |s| UpdateSettingsRequest { crossfade_sec: Some(s), ..Default::default() };
        assert!(settings_edit(&req(12)).is_ok());
        assert!(settings_edit(&req(13)).is_err());
    }

    #[test]
    fn taste_dedupes_and_needs_three() {
        let a = ArtistId(Uuid::now_v7());
        let b = ArtistId(Uuid::now_v7());
        assert!(taste_ids(&[a, b, a]).is_err());
        let c = ArtistId(Uuid::now_v7());
        assert_eq!(taste_ids(&[a, b, a, c]).unwrap(), vec![a, b, c]);
    }

    #[test]
    fn cannot_follow_self() {
        let me = UserId(Uuid::now_v7());
        assert!(require_not_self(me, me).is_err());
        assert!(require_not_self(me, UserId(Uuid::now_v7())).is_ok());
    }
}
